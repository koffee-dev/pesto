//! Converts Photoshop `.abr` files to Pesto `.pbrush` brushes (256 px tips, no patterns).
//!
//! Usage: `abr-pack <list.tsv> <out-dir>` where each line of the list is
//! `<category>\t<path to .abr>`. Brushes keep their names; ids are `abr.<category>.<n>`.
//! Identical brushes (same name and settings) are written once.

use pesto_engine::brush::library::Library;
use std::collections::{HashMap, HashSet};
use std::path::Path;

fn slug(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    s.trim_matches('_').to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(list), Some(out)) = (args.get(1), args.get(2)) else {
        eprintln!("usage: abr-pack <list.tsv> <out-dir>");
        std::process::exit(2);
    };
    let out = Path::new(out);
    std::fs::create_dir_all(out).expect("create out dir");
    let text = std::fs::read_to_string(list).expect("read list");
    let mut counters: HashMap<String, usize> = HashMap::new();
    let mut seen: HashSet<String> = HashSet::new();
    let (mut written, mut dupes, mut failed) = (0, 0, 0);
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let Some((category, path)) = line.split_once('\t') else { continue };
        let mut lib = Library::builtin();
        let ids = match lib.load_abr(Path::new(path.trim())) {
            Ok(ids) => ids,
            Err(e) => {
                eprintln!("skip {path}: {e}");
                failed += 1;
                continue;
            }
        };
        for id in ids {
            let mut preset = lib.get(&id);
            // Same brush saved in several libraries: keep one.
            let mut key_preset = preset.clone();
            key_preset.id.clear();
            key_preset.category.clear();
            let key = serde_json::to_string(&key_preset).unwrap_or_default();
            if !seen.insert(key) {
                dupes += 1;
                continue;
            }
            let n = counters.entry(category.to_string()).or_default();
            let new_id = format!("abr.{}.{}", slug(category), n);
            *n += 1;
            preset.id = new_id.clone();
            preset.category = category.to_string();
            lib.upsert(preset);
            match lib.save(&new_id, out) {
                Ok(_) => written += 1,
                Err(e) => {
                    eprintln!("save {new_id}: {e}");
                    failed += 1;
                }
            }
        }
    }
    println!("written {written}, duplicates skipped {dupes}, failed {failed}");
}
