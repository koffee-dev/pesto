//! Replays a `.pinput` recording headlessly and writes the result as a PNG.
//!
//! Usage: pesto-replay <in.pinput> <out.png> [--brushes <dir>]

use pesto_engine::record::{replay_to_rgba, Recording};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(input), Some(output)) = (args.first(), args.get(1)) else {
        eprintln!("usage: pesto-replay <in.pinput> <out.png> [--brushes <dir>]");
        return ExitCode::from(2);
    };
    let brushes = args.iter().position(|a| a == "--brushes").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let rec = match Recording::load(input.as_ref()) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("cannot read {input}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let rgba = match replay_to_rgba(&rec, brushes.as_deref()) {
        Ok(px) => px,
        Err(e) => {
            eprintln!("replay failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(img) = image::RgbaImage::from_raw(rec.canvas.x, rec.canvas.y, rgba) else {
        eprintln!("replay produced an image of the wrong size");
        return ExitCode::FAILURE;
    };
    if let Err(e) = img.save(output) {
        eprintln!("cannot write {output}: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
