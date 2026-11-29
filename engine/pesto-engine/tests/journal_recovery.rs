#[allow(dead_code)]
mod file_roundtrip;

use file_roundtrip::painted_doc;
use glam::Vec2;
use pesto_engine::brush::{DabBlend, DabParams};
use pesto_engine::doc::file::{load, save};
use pesto_engine::doc::journal::{ActionKind, Journal, JournalEntry};
use pesto_engine::doc::Document;
use pesto_engine::geom::IRect;
use pesto_engine::stroke_render::{StrokeRenderer, TipAtlas, TipRef};
use pesto_engine::test_support::gpu;

fn stroke(d: &mut Document, y: f32) -> JournalEntry {
    let g = gpu();
    let mut sr = StrokeRenderer::new(g, TipAtlas::empty(g));
    sr.begin(g, d.size, DabBlend::Normal, 1.0, false);
    let dabs: Vec<_> = (0..40)
        .map(|i| DabParams {
            pos: Vec2::new(40.0 + i as f32 * 12.0, y),
            diameter: 20.0,
            angle: 0.0,
            roundness: 1.0,
            flow: 1.0,
            opacity_scale: 1.0,
            color: [0.0, 0.0, 0.0, 1.0],
            texture_depth: 0.0,
        })
        .collect();
    sr.add_dabs(g, &dabs, TipRef::Round { hardness: 1.0 }, None);
    let id = d.active;
    let tiles: Vec<_> = sr.touched_tiles().into_iter().map(|k| (id, k)).collect();
    sr.merge_into(g, d.layer_mut(id).unwrap().pixels.as_mut().unwrap());
    JournalEntry::capture(d, g, ActionKind::Stroke, &tiles)
}

fn layer_pixels(d: &Document, i: usize) -> Vec<u8> {
    d.layers[i].pixels.as_ref().unwrap().read_rgba8(gpu(), IRect::new(0, 0, d.size.x as i32, d.size.y as i32))
}

#[test]
fn journal_replay_restores_unsaved_strokes() {
    let dir = tempfile::tempdir().unwrap();
    let (file, jpath) = (dir.path().join("a.pesto"), dir.path().join("a.journal"));
    let mut d = painted_doc();
    save(&d, gpu(), &file).unwrap();
    let mut j = Journal::open(&jpath).unwrap();
    j.append(&stroke(&mut d, 400.0)).unwrap();
    let id = d.active;
    let new_layer = d.add_layer(id).unwrap();
    d.active = new_layer;
    j.append(&JournalEntry::capture(&d, gpu(), ActionKind::LayerAdd, &[])).unwrap();
    j.append(&stroke(&mut d, 50.0)).unwrap();
    drop(j);

    let mut back = load(gpu(), &file).unwrap();
    assert_eq!(Journal::replay(&jpath, &mut back, gpu()).unwrap(), 3);
    assert_eq!(back.ids(), d.ids());
    assert_eq!(back.active, d.active);
    for i in 0..d.layers.len() {
        assert_eq!(layer_pixels(&back, i), layer_pixels(&d, i), "layer {i}");
        assert_eq!(back.layers[i].props, d.layers[i].props);
    }
}

#[test]
fn journal_truncated_mid_entry_recovers_prior_entries() {
    let dir = tempfile::tempdir().unwrap();
    let jpath = dir.path().join("t.journal");
    let mut d = painted_doc();
    let mut j = Journal::open(&jpath).unwrap();
    j.append(&stroke(&mut d, 400.0)).unwrap();
    let len_one = std::fs::metadata(&jpath).unwrap().len();
    j.append(&stroke(&mut d, 450.0)).unwrap();
    drop(j);
    let f = std::fs::OpenOptions::new().write(true).open(&jpath).unwrap();
    f.set_len(len_one + 40).unwrap();
    let mut back = painted_doc();
    assert_eq!(Journal::replay(&jpath, &mut back, gpu()).unwrap(), 1);
}

#[test]
fn crc_mismatch_stops_replay() {
    let dir = tempfile::tempdir().unwrap();
    let jpath = dir.path().join("c.journal");
    let mut d = painted_doc();
    let mut j = Journal::open(&jpath).unwrap();
    j.append(&stroke(&mut d, 400.0)).unwrap();
    let len_one = std::fs::metadata(&jpath).unwrap().len() as usize;
    j.append(&stroke(&mut d, 450.0)).unwrap();
    drop(j);
    let mut bytes = std::fs::read(&jpath).unwrap();
    bytes[len_one + 20] ^= 0xFF;
    std::fs::write(&jpath, bytes).unwrap();
    let mut back = painted_doc();
    assert_eq!(Journal::replay(&jpath, &mut back, gpu()).unwrap(), 1);
}

#[test]
fn truncate_empties_journal() {
    let dir = tempfile::tempdir().unwrap();
    let jpath = dir.path().join("e.journal");
    let mut d = painted_doc();
    let mut j = Journal::open(&jpath).unwrap();
    j.append(&stroke(&mut d, 400.0)).unwrap();
    j.truncate().unwrap();
    let mut back = painted_doc();
    assert_eq!(Journal::replay(&jpath, &mut back, gpu()).unwrap(), 0);
}

#[test]
fn missing_journal_replays_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut back = painted_doc();
    assert_eq!(Journal::replay(&dir.path().join("none.journal"), &mut back, gpu()).unwrap(), 0);
}
