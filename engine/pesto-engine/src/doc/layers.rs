//! Structural layer operations: groups and moving layers between them.
//!
//! The layer list stays flat (bottom to top). A group's descendants form one contiguous run
//! directly below the group's own entry, and every layer records its parent group.

use super::document::{DocError, Document, Layer, LayerId, LayerKind, LayerProps};
use std::ops::Range;

/// Groups nest at most this deep (a top-level group is depth 1).
pub const MAX_GROUP_DEPTH: usize = 4;

/// Order, parents and group entries of a document — everything a structural edit changes, without
/// pixels (pixel layers are never created or destroyed by these edits). Used for undo.
#[derive(Debug, PartialEq)]
pub struct Arrangement {
    order: Vec<(LayerId, Option<LayerId>)>,
    groups: Vec<GroupEntry>,
}

#[derive(Debug, PartialEq, Clone)]
struct GroupEntry {
    id: LayerId,
    props: LayerProps,
}

impl Document {
    pub fn is_group(&self, id: LayerId) -> bool {
        self.layer(id).is_some_and(|l| l.kind == LayerKind::Group)
    }

    /// Index range of `id` and all its descendants (the group entry is the last index).
    pub fn subtree_range(&self, id: LayerId) -> Option<Range<usize>> {
        let end = self.index_of(id)?;
        let mut start = end;
        while start > 0 && self.is_descendant(self.layers[start - 1].id, id) {
            start -= 1;
        }
        Some(start..end + 1)
    }

    /// Whether `id` is (transitively) inside group `ancestor`.
    pub fn is_descendant(&self, id: LayerId, ancestor: LayerId) -> bool {
        let mut p = self.layer(id).and_then(|l| l.parent);
        while let Some(g) = p {
            if g == ancestor {
                return true;
            }
            p = self.layer(g).and_then(|l| l.parent);
        }
        false
    }

    /// Descendants of `id`, bottom to top.
    pub fn descendants(&self, id: LayerId) -> Vec<LayerId> {
        match self.subtree_range(id) {
            Some(r) => self.layers[r.start..r.end - 1].iter().map(|l| l.id).collect(),
            None => Vec::new(),
        }
    }

    /// 0 for top-level layers, 1 inside a top-level group, ...
    pub fn depth(&self, id: LayerId) -> usize {
        let mut d = 0;
        let mut p = self.layer(id).and_then(|l| l.parent);
        while let Some(g) = p {
            d += 1;
            p = self.layer(g).and_then(|l| l.parent);
        }
        d
    }

    /// Deepest group nesting inside `id` (0 for a plain layer, 1 for a group of plain layers).
    fn inner_depth(&self, id: LayerId) -> usize {
        if !self.is_group(id) {
            return 0;
        }
        1 + self.descendants(id).iter().filter(|c| self.layer(**c).and_then(|l| l.parent) == Some(id)).map(|c| self.inner_depth(*c)).max().unwrap_or(0)
    }

    /// Siblings under `parent` (top level when `None`), bottom to top.
    pub fn children(&self, parent: Option<LayerId>) -> Vec<LayerId> {
        self.layers.iter().filter(|l| l.parent == parent).map(|l| l.id).collect()
    }

    fn take_run(&mut self, id: LayerId) -> Result<Vec<Layer>, DocError> {
        let r = self.subtree_range(id).ok_or(DocError::NotFound)?;
        Ok(self.layers.drain(r).collect())
    }

    /// Index at which a run lands as sibling number `slot` (bottom to top) under `parent`.
    fn slot_index(&self, parent: Option<LayerId>, slot: usize) -> usize {
        let sibs = self.children(parent);
        match sibs.get(slot) {
            Some(s) => self.subtree_range(*s).map_or(0, |r| r.start),
            None => match sibs.last() {
                Some(last) => self.index_of(*last).map_or(0, |i| i + 1),
                // Empty group: directly below its entry; empty top level: the start.
                None => parent.and_then(|g| self.index_of(g)).unwrap_or(0),
            },
        }
    }

    fn insert_run(&mut self, at: usize, run: Vec<Layer>) {
        let at = at.min(self.layers.len());
        self.layers.splice(at..at, run);
    }

    /// Wraps `ids` (siblings; nested selections are folded into their selected ancestor) in a new
    /// group placed where the topmost of them was. The group becomes active.
    pub fn group(&mut self, ids: &[LayerId]) -> Result<LayerId, DocError> {
        let mut roots: Vec<LayerId> = ids.iter().copied().filter(|id| !ids.iter().any(|a| a != id && self.is_descendant(*id, *a))).collect();
        if roots.is_empty() || roots.iter().any(|id| self.index_of(*id).is_none()) {
            return Err(DocError::NotFound);
        }
        let parent = self.layer(roots[0]).and_then(|l| l.parent);
        if roots.iter().any(|id| self.layer(*id).and_then(|l| l.parent) != parent) {
            return Err(DocError::NotSiblings);
        }
        let inner = roots.iter().map(|id| self.inner_depth(*id)).max().unwrap_or(0);
        if self.depth(roots[0]) + 1 + inner > MAX_GROUP_DEPTH {
            return Err(DocError::TooDeep(MAX_GROUP_DEPTH as u32));
        }
        roots.sort_by_key(|id| self.index_of(*id));
        let top = *roots.last().expect("non-empty");
        // Slot of the topmost root among its siblings, counted without the moved runs.
        let sibs: Vec<LayerId> = self.children(parent).into_iter().filter(|s| !roots.contains(s)).collect();
        let top_index = self.index_of(top).expect("exists");
        let slot = sibs.iter().filter(|s| self.index_of(**s).is_some_and(|i| i < top_index)).count();
        let mut moved = Vec::new();
        for id in &roots {
            moved.extend(self.take_run(*id)?);
        }
        let gid = LayerId(self.alloc_id());
        let n = self.layers.iter().chain(moved.iter()).filter(|l| l.kind == LayerKind::Group).count() + 1;
        for l in moved.iter_mut() {
            if roots.contains(&l.id) {
                l.parent = Some(gid);
            }
        }
        moved.push(Layer { id: gid, kind: LayerKind::Group, props: LayerProps::named(format!("Group {n}")), pixels: None, mask: None, parent });
        let at = self.slot_index(parent, slot);
        self.insert_run(at, moved);
        self.active = gid;
        Ok(gid)
    }

    /// Removes group `id`, keeping its contents in place under the group's parent.
    pub fn ungroup(&mut self, id: LayerId) -> Result<(), DocError> {
        if !self.is_group(id) {
            return Err(DocError::NotFound);
        }
        let idx = self.index_of(id).expect("exists");
        let parent = self.layers[idx].parent;
        for l in self.layers.iter_mut() {
            if l.parent == Some(id) {
                l.parent = parent;
            }
        }
        self.layers.remove(idx);
        if self.active == id {
            self.active = self.layers.get(idx.saturating_sub(1)).map_or(self.layers[0].id, |l| l.id);
        }
        Ok(())
    }

    /// Moves `id` (with its contents) into `group` (top level when `None`) as sibling number
    /// `index` (bottom to top).
    pub fn move_into(&mut self, id: LayerId, group: Option<LayerId>, index: usize) -> Result<(), DocError> {
        if let Some(g) = group {
            if g == id || self.is_descendant(g, id) || !self.is_group(g) {
                return Err(DocError::NotFound);
            }
            if self.depth(g) + 1 + self.inner_depth(id) > MAX_GROUP_DEPTH {
                return Err(DocError::TooDeep(MAX_GROUP_DEPTH as u32));
            }
        }
        let mut run = self.take_run(id)?;
        if let Some(root) = run.last_mut() {
            root.parent = group;
        }
        let at = self.slot_index(group, index);
        self.insert_run(at, run);
        Ok(())
    }

    /// Moves `id` (with its contents) among its siblings so that it ends up at list index `to`
    /// as nearly as the group structure allows.
    pub fn move_tree(&mut self, id: LayerId, to: usize) -> Result<(), DocError> {
        let parent = self.layer(id).ok_or(DocError::NotFound)?.parent;
        let sibs: Vec<LayerId> = self.children(parent).into_iter().filter(|s| *s != id).collect();
        let len = self.subtree_range(id).map_or(1, |r| r.len());
        // Sibling slot whose start is nearest the requested entry position.
        let target = to.saturating_sub(len - 1);
        let run = self.take_run(id)?;
        let slot = sibs.iter().filter(|s| self.subtree_range(**s).is_some_and(|r| r.start < target)).count();
        let at = self.slot_index(parent, slot);
        self.insert_run(at, run);
        Ok(())
    }

    pub fn arrangement(&self) -> Arrangement {
        Arrangement {
            order: self.layers.iter().map(|l| (l.id, l.parent)).collect(),
            groups: self.layers.iter().filter(|l| l.kind == LayerKind::Group).map(|l| GroupEntry { id: l.id, props: l.props.clone() }).collect(),
        }
    }

    /// Restores `a` (creating or removing group entries as needed) and returns the arrangement it
    /// replaced.
    pub fn set_arrangement(&mut self, a: Arrangement) -> Arrangement {
        let before = self.arrangement();
        let mut pool: Vec<Layer> = std::mem::take(&mut self.layers);
        for (id, parent) in &a.order {
            let layer = match pool.iter().position(|l| l.id == *id) {
                Some(i) => Some(pool.swap_remove(i)),
                None => a.groups.iter().find(|g| g.id == *id).map(|g| Layer {
                    id: g.id,
                    kind: LayerKind::Group,
                    props: g.props.clone(),
                    pixels: None,
                    mask: None,
                    parent: None,
                }),
            };
            if let Some(mut l) = layer {
                l.parent = *parent;
                self.layers.push(l);
            }
        }
        // Pixel layers missing from `a` (should not happen) are kept on top rather than lost.
        self.layers.extend(pool.into_iter().filter(|l| l.kind != LayerKind::Group));
        if self.index_of(self.active).is_none() {
            self.active = self.layers.last().map_or(LayerId(0), |l| l.id);
        }
        before
    }
}
