mod checks;
mod generation;
mod requests;

use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Output};
use tempfile::NamedTempFile;

fn request(body: &str) -> NamedTempFile {
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(body.as_bytes()).unwrap();
    file
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flash-mlx"))
        .args(args)
        .output()
        .unwrap()
}

fn generation<'a>(model: &'a str, request: &'a str, output: &'a str) -> [&'a str; 8] {
    [
        "generate_audio",
        "--draft",
        "--model",
        model,
        "--request",
        request,
        "--output",
        output,
    ]
}

fn report(args: &[&str], exit: i32) -> Value {
    let output = run(args);
    assert_eq!(output.status.code(), Some(exit), "{args:?}: {output:?}");
    let response: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(response.is_object());
    response
}

fn failure(args: &[&str], exit: i32, code: &str, field: &str) {
    let response = report(args, exit);
    assert_eq!(response["available"], false);
    let error = &response["error"];
    assert_eq!(error["code"], code, "{args:?}: {error}");
    assert_eq!(error["field"], field, "{args:?}: {error}");
    for key in ["message", "hint"] {
        assert!(error[key].as_str().is_some_and(|s| !s.is_empty()));
    }
}

#[test]
fn generation_requires_opt_in_on_every_call() {
    failure(
        &[
            "generate_audio",
            "--model",
            "missing",
            "--request",
            "examples/piano.json",
            "--output",
            "out.wav",
        ],
        2,
        "draft_required",
        "--draft",
    );
}

#[test]
fn options_belong_to_one_command_and_need_one_value() {
    for (args, field) in [
        (&["describe", "--draft"][..], "--draft"),
        (&["check", "--request"], "--request"),
        (&["check", "--model", "--request", "file"], "--model"),
        (&["check", "--device", ""], "--device"),
        (&["check", "--model", "a", "--model", "b"], "--model"),
        (&["check", "--output", "file.wav"], "--output"),
        (&["check", "--bits", "4"], "--bits"),
        (&["check", ""], ""),
        (&["generate_audio", "--draft", "--draft"], "--draft"),
        (&["generate_audio", "--draft"], "--model"),
        (&["generate_audio", "--draft", "--model", "m"], "--request"),
        (
            &[
                "generate_audio",
                "--draft",
                "--model",
                "m",
                "--request",
                "r",
            ],
            "--output",
        ),
    ] {
        failure(args, 2, "invalid_request", field);
    }
    let response = report(&["transcribe_audio"], 2);
    assert_eq!(response["error"]["code"], "unsupported_operation");
    assert!(response["error"]["field"].is_null());
}

#[test]
fn desktop_commands_keep_their_protocol() {
    let probe = run(&["--self-test"]);
    assert!(probe.status.success());
    assert_eq!(probe.stdout, b"flash-mlx/1\n");
    let invalid = request(r#"{"caption":"Piano"}"#);
    for args in [
        &["serve", "--models"][..],
        &["--models", "m"],
        &[
            "--models",
            "m",
            "--bits",
            "4",
            "--request",
            invalid.path().to_str().unwrap(),
            "--out",
            "a.wav",
            "--report",
            "r.json",
        ],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(output.stderr.starts_with(b"flash-mlx: "));
    }
}

#[test]
fn describe_declares_only_the_text_draft_without_a_local_probe() {
    let description = report(&["describe"], 0);
    assert_eq!(description["engine"], "ace-music-flash-mlx");
    assert_eq!(description["backend"], "mlx");
    assert_eq!(description["target"], "macos-arm64");
    assert_eq!(description["default_device"], "Metal");
    assert_eq!(
        description["checks"],
        json!({"device":"draft","model":"draft","request":"draft"})
    );
    assert!(description.get("available").is_none());
    let audio = &description["operations"]["generate_audio"];
    assert_eq!(audio["status"], "draft");
    assert_eq!(audio["opt_in"], true);
    assert_eq!(audio["opt_in_flag"], "--draft");
    assert_eq!(audio["modes"]["text"]["required"], json!(["caption"]));
    assert_eq!(
        audio["modes"]["text"]["required_with_lyrics"],
        json!(["language"])
    );
    assert_eq!(audio["defaults"]["duration_seconds"], 30);
    assert_eq!(audio["defaults"]["seed"], 0);
    assert_eq!(audio["limits"]["max_seed"], u32::MAX);
    assert_eq!(audio["limits"]["max_frames"], 768);
    assert_eq!(audio["samplers"], json!(["midpoint", "euler", "ab3"]));
    assert!(audio["modes"].get("replay").is_none());
    assert_eq!(audio["output"]["encoding"], "s24le");
    assert_eq!(
        audio["options"],
        json!({
            "dit_precision": {
                "name": "DiT precision", "status": "draft",
                "values": ["BF16", "8-bit", "4-bit"], "default": "BF16"
            },
            "low_vram": {
                "name": "Low VRAM", "status": "draft",
                "values": [false, true], "default": false
            }
        })
    );
    let precision = &description["model"]["precision"];
    assert_eq!(precision["language_model"]["lm-mlx-4bit"], "4-bit");
    assert_eq!(precision["language_model"]["lm-mlx-8bit"], "8-bit");
    for component in ["drafter", "text_encoders"] {
        assert_eq!(precision[component]["same_as"], "language_model");
    }
    assert_eq!(
        precision["dit"],
        json!({"stored": "BF16", "option": "dit_precision"})
    );
}
