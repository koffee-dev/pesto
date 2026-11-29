//! Photoshop `.abr` import. Fixtures are synthesised here (Adobe's brushes are not redistributable);
//! set `PESTO_REAL_ABR=<path>` to also parse a real file from your own Photoshop/Fresco library.

use glam::UVec2;
use pesto_engine::brush::abr::parse_abr;
use pesto_engine::brush::{Control, TipShape};
use pesto_engine::runtime::{Command, Engine, EngineConfig, Event, SurfaceTarget};

struct W(Vec<u8>);

impl W {
    fn u8(&mut self, v: u8) -> &mut Self { self.0.push(v); self }
    fn u16(&mut self, v: u16) -> &mut Self { self.0.extend(v.to_be_bytes()); self }
    fn u32(&mut self, v: u32) -> &mut Self { self.0.extend(v.to_be_bytes()); self }
    fn i32(&mut self, v: i32) -> &mut Self { self.0.extend(v.to_be_bytes()); self }
    fn bytes(&mut self, b: &[u8]) -> &mut Self { self.0.extend_from_slice(b); self }
    fn uni(&mut self, s: &str) -> &mut Self {
        let u: Vec<u16> = s.encode_utf16().chain([0]).collect();
        self.u32(u.len() as u32);
        for c in u { self.u16(c); }
        self
    }
    fn key(&mut self, k: &str) -> &mut Self {
        if k.len() == 4 { self.u32(0).bytes(k.as_bytes()) } else { self.u32(k.len() as u32).bytes(k.as_bytes()) }
    }
    fn untf(&mut self, k: &str, unit: &str, v: f64) -> &mut Self { self.key(k).bytes(b"UntF").bytes(unit.as_bytes()).bytes(&v.to_be_bytes()) }
    fn long(&mut self, k: &str, v: i32) -> &mut Self { self.key(k).bytes(b"long").i32(v) }
    fn boolean(&mut self, k: &str, v: bool) -> &mut Self { self.key(k).bytes(b"bool").u8(v as u8) }
    fn text(&mut self, k: &str, v: &str) -> &mut Self { self.key(k).bytes(b"TEXT").uni(v) }
    fn obj(&mut self, k: &str, class: &str, n: u32) -> &mut Self { self.key(k).bytes(b"Objc").uni("").key(class).u32(n) }
}

/// 8-bit 4x4 tip: a filled 2x2 centre.
fn tip_rows() -> Vec<Vec<u8>> {
    (0..4).map(|y| (0..4).map(|x| if (1..3).contains(&x) && (1..3).contains(&y) { 255 } else { 0 }).collect()).collect()
}

fn v2_file() -> Vec<u8> {
    let mut w = W(Vec::new());
    w.u16(2).u16(2);
    // Computed: spacing 25, diameter 30, roundness 50, angle 30, hardness 80.
    w.u16(1).u32(14).u32(0).u16(25).u16(30).u16(50).u16(30).u16(80);
    // Sampled, raw 8-bit 4x4, named "Dot".
    let mut body = W(Vec::new());
    body.u32(0).u16(10).uni("Dot").u8(1).bytes(&[0; 8]).i32(0).i32(0).i32(4).i32(4).u16(8).u8(0);
    for row in tip_rows() { body.bytes(&row); }
    w.u16(2).u32(body.0.len() as u32).bytes(&body.0);
    w.0
}

fn packbits(row: &[u8]) -> Vec<u8> {
    // Literal run of the whole row (valid PackBits).
    let mut out = vec![(row.len() - 1) as u8];
    out.extend_from_slice(row);
    out
}

fn v10_file() -> Vec<u8> {
    let id = "0de70a7e-076e-7f41-b594-5c904a7eb031";
    // samp: one RLE tip.
    let mut tip = W(Vec::new());
    tip.u8(id.len() as u8).bytes(id.as_bytes());
    tip.bytes(&vec![0u8; 301 - 1 - id.len()]);
    tip.i32(0).i32(0).i32(4).i32(4).u16(8).u8(1);
    let rows: Vec<Vec<u8>> = tip_rows().iter().map(|r| packbits(r)).collect();
    for r in &rows { tip.u16(r.len() as u16); }
    for r in &rows { tip.bytes(r); }
    let mut samp = W(Vec::new());
    samp.u32(tip.0.len() as u32).bytes(&tip.0);
    while samp.0.len() % 4 != 0 { samp.u8(0); }
    // desc: one brushPreset.
    let mut d = W(Vec::new());
    d.u32(16).uni("").key("null").u32(1);
    d.key("Brsh").bytes(b"VlLs").u32(1).bytes(b"Objc").uni("").key("brushPreset").u32(6);
    d.text("Nm  ", "Kyle Pencil");
    d.obj("Brsh", "sampledBrush", 5).untf("Dmtr", "#Pxl", 40.0).untf("Angl", "#Ang", 30.0).untf("Rndn", "#Prc", 50.0).untf("Spcn", "#Prc", 25.0).text("sampledData", id);
    d.boolean("useTipDynamics", true);
    d.untf("minimumDiameter", "#Prc", 10.0);
    d.obj("szVr", "brVr", 3).long("bVTy", 2).untf("jitter", "#Prc", 40.0).untf("Mnm ", "#Prc", 0.0);
    d.obj("toolOptions", "brushPreset", 2).long("flow", 80).long("opacity", 90);
    let mut f = W(Vec::new());
    f.u16(10).u16(2);
    f.bytes(b"8BIMsamp").u32(samp.0.len() as u32).bytes(&samp.0);
    f.bytes(b"8BIMdesc").u32(d.0.len() as u32).bytes(&d.0);
    f.0
}

#[test]
fn parses_v2_computed_and_sampled_brushes() {
    let b = parse_abr(&v2_file()).unwrap();
    assert_eq!(b.len(), 2);
    let c = &b[0].preset;
    assert_eq!(c.tip, TipShape::Round { hardness: 0.8 });
    assert_eq!((c.spacing, c.defaults.size_px, c.roundness, c.angle_deg), (0.25, 30.0, 0.5, 30.0));
    assert_eq!(b[1].name, "Dot");
    let tip = b[1].tip.as_ref().expect("sampled tip");
    assert_eq!(tip.size, 256);
    assert!(tip.data[128 * 256 + 128] > 200, "centre is ink");
    assert_eq!(tip.data[0], 0, "corner is empty");
}

#[test]
fn parses_v6_sampled_rle_tip_and_descriptor_values() {
    let b = parse_abr(&v10_file()).unwrap();
    assert_eq!(b.len(), 1);
    let p = &b[0].preset;
    assert_eq!(b[0].name, "Kyle Pencil");
    assert!(b[0].tip.as_ref().is_some_and(|t| t.data[128 * 256 + 128] > 200));
    assert_eq!(p.spacing, 0.25);
    assert_eq!(p.angle_deg, 30.0);
    assert_eq!(p.roundness, 0.5);
    assert_eq!(p.defaults.size_px, 40.0);
    assert_eq!(p.size_jitter.control, Control::PenPressure);
    assert!((p.size_jitter.amount - 0.4).abs() < 1e-6 && (p.size_jitter.minimum - 0.1).abs() < 1e-6);
    assert!((p.defaults.flow - 0.8).abs() < 1e-6 && (p.defaults.opacity - 0.9).abs() < 1e-6);
}

#[test]
fn sixteen_bit_tips_downsample_to_8_bit() {
    let mut w = W(Vec::new());
    w.u16(1).u16(1);
    let mut body = W(Vec::new());
    body.u32(0).u16(10).u8(1).bytes(&[0; 8]).i32(0).i32(0).i32(2).i32(2).u16(16).u8(0);
    body.bytes(&[0xFF, 0x10, 0x80, 0x00, 0x00, 0x00, 0xFF, 0xFF]);
    w.u16(2).u32(body.0.len() as u32).bytes(&body.0);
    let b = parse_abr(&w.0).unwrap();
    let t = b[0].tip.as_ref().unwrap();
    assert!(t.data[0] > 200 && t.data[255 * 256 + 255] > 200, "high bytes kept");
}

#[test]
fn corrupt_file_returns_error_not_panic() {
    for file in [v2_file(), v10_file()] {
        for cut in (0..file.len()).step_by(37) {
            let _ = parse_abr(&file[..cut]);
        }
    }
    assert!(parse_abr(&[0, 99, 0, 0]).is_err());
}

#[test]
fn imported_abr_renders_preview() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("My Brushes.abr");
    std::fs::write(&path, v10_file()).unwrap();
    let e = Engine::start(EngineConfig { cache_dir: dir.path().join("cache"), ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(64) });
    e.send(Command::ImportBrushes(path));
    e.send(Command::RenderBrushPreview { id: "abr.my_brushes.0".into(), width: 200, height: 60, size_px: 20.0, color: [0.0, 0.0, 0.0, 1.0] });
    e.sync();
    let evs = e.poll_events();
    let brushes = evs.iter().find_map(|ev| if let Event::Brushes(b) = ev { Some(b.clone()) } else { None }).expect("Brushes");
    let b = brushes.iter().find(|b| b.id == "abr.my_brushes.0").expect("imported brush listed");
    assert_eq!((b.name.as_str(), b.category.as_str()), ("Kyle Pencil", "My Brushes"));
    let png = evs.iter().find_map(|ev| if let Event::BrushPreview { png, .. } = ev { Some(png.clone()) } else { None }).unwrap();
    assert!(image::load_from_memory(&png).unwrap().to_rgba8().pixels().any(|p| p[3] > 100));
}

#[test]
fn real_abr_file_parses_when_provided() {
    let Some(path) = std::env::var_os("PESTO_REAL_ABR") else { return };
    let bytes = std::fs::read(&path).unwrap();
    let b = parse_abr(&bytes).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    assert!(!b.is_empty());
    for brush in &b {
        eprintln!("{} size {} spacing {} tip {}", brush.name, brush.preset.defaults.size_px, brush.preset.spacing, brush.tip.is_some());
    }
}
