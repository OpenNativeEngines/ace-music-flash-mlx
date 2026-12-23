use super::*;

#[test]
fn the_shared_piano_request_can_be_checked_without_a_model_or_device() {
    let response = report(&["check", "--request", "examples/piano.json"], 0);
    assert_eq!(
        response,
        json!({
            "available": null, "device": null, "model_verified": false, "request_check": "static"
        })
    );
}

#[test]
fn text_defaults_and_the_entire_frame_range_are_valid_without_hardware() {
    for data in [
        r#"{"caption":"Piano"}"#,
        r#"{"caption":"Piano","seed":-0}"#,
        r#"{"caption":"Piano","duration_seconds":0.04,"steps":1,"seed":0}"#,
        r#"{"caption":"Piano","mode":"text","duration_seconds":30.72,"sampler":"ab3","steps":64,"bpm":300,"timesignature":16,"seed":4294967295}"#,
        r#"{"caption":"Piano","lyrics":"One\r\nTwo","language":"no","sampler":"euler"}"#,
    ] {
        let file = request(data);
        let response = report(&["check", "--request", file.path().to_str().unwrap()], 0);
        assert_eq!(response["request_check"], "static");
    }
}

#[test]
fn check_and_generation_reject_invalid_durations_and_seeds_before_local_checks() {
    for (field, values) in [
        ("duration", &["10"][..]),
        (
            "duration_seconds",
            &[
                "0",
                "0.05",
                "30.76",
                "1.00000000000000001",
                "true",
                "\"10\"",
            ],
        ),
        ("seed", &["-1", "4294967296", "-0.0", "1.0", "1e0", "null"]),
    ] {
        for value in values {
            let file = request(&format!(r#"{{"caption":"Piano","{field}":{value}}}"#));
            let path = file.path().to_str().unwrap();
            failure(&["check", "--request", path], 2, "invalid_request", field);
            failure(
                &generation("missing", path, "out.wav"),
                2,
                "invalid_request",
                field,
            );
        }
    }
}

#[test]
fn malformed_text_and_legacy_sampler_aliases_are_never_repaired() {
    for (field, values) in [
        (
            "caption",
            vec![
                json!(" \r\n"),
                json!("<|endoftext|>"),
                json!("</think>"),
                json!("\0"),
                json!("é".repeat(2001)),
            ],
        ),
        ("lyrics", vec![json!("<think>")]),
        ("language", vec![json!("en")]),
        (
            "keyscale",
            vec![json!(""), json!("é".repeat(17)), json!("C\rD")],
        ),
        ("bpm", vec![json!(0), json!(301), json!(true)]),
        ("timesignature", vec![json!(0), json!(17), json!("4")]),
        ("steps", vec![json!(0), json!(65)]),
        (
            "sampler",
            vec![json!("euler16"), json!("euler50"), json!("other")],
        ),
        ("mode", vec![json!("unknown")]),
    ] {
        for value in values {
            let mut input = json!({"caption": "Piano"});
            input[field] = value;
            let file = request(&input.to_string());
            failure(
                &["check", "--request", file.path().to_str().unwrap()],
                2,
                "invalid_request",
                field,
            );
        }
    }
    for body in [
        r#"{"caption":"Piano","lyrics":"Hello"}"#,
        r#"{"caption":"Piano","lyrics":"Hi","language":"EN"}"#,
    ] {
        let file = request(body);
        failure(
            &["check", "--request", file.path().to_str().unwrap()],
            2,
            "invalid_request",
            "language",
        );
    }
}

#[test]
fn every_declared_choice_passes_the_static_check() {
    let description = report(&["describe"], 0);
    let options = &description["operations"]["generate_audio"]["options"];
    for (field, option) in options.as_object().unwrap() {
        for value in option["values"].as_array().unwrap() {
            let mut input = json!({"caption": "Piano"});
            input[field] = value.clone();
            let file = request(&input.to_string());
            let path = file.path().to_str().unwrap();
            let response = report(&["check", "--request", path], 0);
            assert_eq!(response["request_check"], "static");
            failure(
                &generation("missing", path, "out.wav"),
                4,
                "model_missing",
                "--model",
            );
        }
    }
}

#[test]
fn unsupported_choices_are_distinct_from_malformed_values() {
    for (field, code, values) in [
        ("mode", "unsupported_option", vec![json!("replay")]),
        (
            "dit_precision",
            "invalid_request",
            vec![
                json!("INT4"),
                json!("bf16"),
                json!(4),
                json!(null),
                json!({"BF16": null}),
            ],
        ),
        (
            "low_vram",
            "invalid_request",
            vec![json!(1), json!("true"), json!(null)],
        ),
        (
            "language_model_quantization",
            "invalid_request",
            vec![json!(4), json!("BF16")],
        ),
        (
            "language_model_quantization",
            "unsupported_option",
            vec![json!("4-bit"), json!("8-bit")],
        ),
    ] {
        for value in values {
            let mut input = json!({"caption": "Piano"});
            input[field] = value;
            let file = request(&input.to_string());
            let path = file.path().to_str().unwrap();
            failure(&["check", "--request", path], 2, code, field);
            failure(&generation("missing", path, "out.wav"), 2, code, field);
        }
    }
}

#[test]
fn only_one_utf8_object_with_distinct_keys_is_accepted() {
    let invalid = |path: &str| {
        failure(
            &["check", "--request", path],
            2,
            "invalid_request",
            "--request",
        )
    };
    invalid("examples");
    invalid("examples/absent.json");
    for data in [
        "",
        "null",
        "[]",
        "true",
        "{",
        r#"{"caption":"Piano"} {}"#,
        r#"{"caption":"Piano","capt\u0069on":"Guitar"}"#,
        r#"{"caption":"Piano","bpm":NaN}"#,
    ] {
        let file = request(data);
        invalid(file.path().to_str().unwrap());
    }
    let mut file = request(r#"{"caption":"Piano"}"#);
    file.write_all(&[0xff]).unwrap();
    invalid(file.path().to_str().unwrap());
    let max = 4 * 1024 * 1024;
    let data = r#"{"caption":"Piano"}"#;
    let mut large = request(&format!("{data}{}", " ".repeat(max - data.len())));
    report(&["check", "--request", large.path().to_str().unwrap()], 0);
    large.write_all(b" ").unwrap();
    invalid(large.path().to_str().unwrap());
}
