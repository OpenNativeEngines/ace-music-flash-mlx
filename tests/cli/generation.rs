use super::*;

/// Generate one second of music. FLASH_MODELS is a checkpoint with one language model.
fn wav(options: Value) -> Vec<u8> {
    let model = std::env::var("FLASH_MODELS").expect("Set FLASH_MODELS");
    let mut input = json!({"caption": "Piano", "duration_seconds": 1, "steps": 2});
    let fields = input.as_object_mut().unwrap();
    fields.extend(options.as_object().unwrap().clone());
    let file = request(&input.to_string());
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("piano.wav");
    let call = generation(
        &model,
        file.path().to_str().unwrap(),
        output.to_str().unwrap(),
    );
    assert_eq!(report(&call, 0)["sample_frames"], 48_000);
    std::fs::read(output).unwrap()
}

#[test]
#[ignore = "needs the model files and Metal"]
fn only_dit_precision_changes_the_audio() {
    let [published, eight, four] = ["BF16", "8-bit", "4-bit"].map(|precision| {
        let [off, on] = [false, true]
            .map(|low_vram| wav(json!({"dit_precision": precision, "low_vram": low_vram})));
        assert!(off == on, "Low VRAM changed {precision}");
        off
    });
    assert!(published == wav(json!({})));
    assert!(published != eight && published != four && eight != four);
}
