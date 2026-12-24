use super::*;

#[test]
fn failures_follow_the_order_of_the_shared_draft() {
    failure(
        &["generate_audio", "--bogus"],
        2,
        "invalid_request",
        "--bogus",
    );
    failure(&["generate_audio"], 2, "draft_required", "--draft");
    failure(
        &["check", "--device", "Vulkan99", "--model", "absent"],
        4,
        "model_missing",
        "--model",
    );
    let output = "examples/piano.json";
    for (data, code, field) in [
        (r#"{"mode":"replay"}"#, "unsupported_option", "mode"),
        (
            r#"{"caption":"Piano","dit_precision":"4-bit","bpm":0}"#,
            "invalid_request",
            "bpm",
        ),
        (
            r#"{"caption":"Piano","low_vram":true,"other":0}"#,
            "invalid_request",
            "other",
        ),
        (
            r#"{"caption":"Piano","dit_precision":"4-bit","language_model_quantization":"4-bit"}"#,
            "unsupported_option",
            "language_model_quantization",
        ),
        (
            r#"{"caption":"Piano","language_model_quantization":"4-bit","low_vram":1}"#,
            "invalid_request",
            "low_vram",
        ),
        (r#"{"caption":"Piano","":true}"#, "invalid_request", ""),
    ] {
        let file = request(data);
        let path = file.path().to_str().unwrap();
        failure(
            &["check", "--model", "missing", "--request", path],
            2,
            code,
            field,
        );
        failure(&generation("missing", path, output), 2, code, field);
    }
}

#[test]
fn local_checks_never_fall_back_to_another_device() {
    for device in ["CPU", "Vulkan0", "Metal1", "metal"] {
        failure(
            &["check", "--device", device],
            3,
            "device_unavailable",
            "--device",
        );
        failure(
            &[
                "check",
                "--device",
                device,
                "--request",
                "examples/piano.json",
            ],
            3,
            "device_unavailable",
            "--device",
        );
        let report = report(&["check", "--device", device], 3);
        assert!(report["error"]["message"]
            .as_str()
            .unwrap()
            .contains(device));
    }
}

#[test]
fn incomplete_or_invalid_models_fail_before_any_device_probe_or_output() {
    let dir = tempfile::tempdir().unwrap();
    let model = dir.path().to_str().unwrap();
    let output = dir.path().join("piano.wav");
    let piano = "examples/piano.json";
    failure(&["check", "--model", model], 4, "model_missing", "--model");
    failure(
        &["check", "--model", model, "--request", piano],
        4,
        "model_missing",
        "--model",
    );
    failure(
        &generation(model, piano, output.to_str().unwrap()),
        4,
        "model_missing",
        "--model",
    );
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    failure(&["check", "--model", piano], 4, "model_invalid", "--model");
    let lm = dir.path().join("lm-mlx-4bit");
    std::fs::create_dir(&lm).unwrap();
    let missing = report(&["check", "--model", model], 4);
    assert_eq!(missing["error"]["code"], "model_missing");
    assert!(missing["error"]["message"]
        .as_str()
        .unwrap()
        .contains("model.safetensors"));
    std::fs::write(lm.join("model.safetensors"), "bad").unwrap();
    failure(&["check", "--model", model], 4, "model_invalid", "--model");
    std::fs::create_dir(dir.path().join("lm-mlx-8bit")).unwrap();
    let both = report(&["check", "--model", model, "--request", piano], 4);
    assert_eq!(both["error"]["code"], "model_invalid");
    assert!(both["error"]["message"]
        .as_str()
        .unwrap()
        .contains("Ambiguous"));
}

#[test]
fn generation_requires_a_fresh_file_in_an_existing_directory() {
    let dir = tempfile::tempdir().unwrap();
    let existing = dir.path().join("piano.wav");
    std::fs::write(&existing, b"keep me").unwrap();
    let link = dir.path().join("link.wav");
    std::os::unix::fs::symlink(dir.path().join("absent"), &link).unwrap();
    for path in [&existing, &link, &dir.path().join("missing/piano.wav")] {
        failure(
            &generation("missing", "examples/piano.json", path.to_str().unwrap()),
            5,
            "output_failed",
            "--output",
        );
    }
    assert_eq!(std::fs::read(existing).unwrap(), b"keep me");
    assert_eq!(dir.path().read_dir().unwrap().count(), 2);
}
