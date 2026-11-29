use pesto_engine::brush::*;

#[test]
fn brush_json_roundtrip() {
    let p = BrushPreset {
        id: "pesto.test".into(),
        name: "Test".into(),
        tip: TipShape::Bitmap { image: "tips/pencil.png".into() },
        size_jitter: Jitter { amount: 0.3, control: Control::PenPressure, minimum: 0.1 },
        scatter: Some(Scatter { amount: 0.5, both_axes: false, count: 2, count_jitter: Jitter::default() }),
        texture: Some(Texture { grain: "grains/paper.png".into(), mode: TextureMode::Subtract, ..Default::default() }),
        dab_blend: DabBlend::Multiply,
        ..Default::default()
    };
    let json = serde_json::to_string(&p).unwrap();
    assert_eq!(serde_json::from_str::<BrushPreset>(&json).unwrap(), p);
}

#[test]
fn minimal_json_uses_defaults() {
    let p: BrushPreset = serde_json::from_str(r#"{"id":"x","name":"x"}"#).unwrap();
    assert_eq!(p.spacing, BrushPreset::default().spacing);
    assert!(matches!(p.tip, TipShape::Round { .. }));
}
