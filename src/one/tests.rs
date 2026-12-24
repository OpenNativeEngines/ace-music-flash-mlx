use super::{
    checkpoint::Checkpoint, describe::describe, device, error::Code, inputs::Inputs,
    output::Output, request::TextRequest,
};
use crate::{
    model::{decoder::SAMPLES_PER_FRAME, precision::DitPrecision},
    solver::Method,
};
use mlx_rs::{Device, Stream};

#[test]
fn piano_supplies_a_fixed_plan_and_exactly_ten_seconds() {
    let request = TextRequest::read("examples/piano.json").unwrap();
    assert_eq!(request.frames, 250);
    assert_eq!(request.frames * SAMPLES_PER_FRAME, 480_000);
    assert_eq!(
        (request.seed, request.steps, request.sampler),
        (42, 16, Method::Midpoint)
    );
    let prompt = request.music_prompt();
    assert!(prompt.contains("# Lyric\n[Instrumental]\n\n\n# Reference\nnone\nuse_abc: false"));
    assert!(prompt.ends_with(
        "<think>\nbpm: 84\ncaption: \"A warm felt piano playing a slow repeating melody, soft brushed drums, intimate room sound\"\nduration: 10\nkeyscale: \"D minor\"\nlanguage: zxx\ntimesignature: 4\n</think>\n\n"
    ));
    let conditions = request.conditions();
    assert!(conditions
        .caption
        .contains("- bpm: 84\n- timesignature: 4\n- keyscale: D minor\n- duration: 10 seconds\n"));
    assert_eq!(
        conditions.lyrics,
        "# Languages\nzxx\n\n# Lyric\n[Instrumental]<|endoftext|>\n"
    );
}

#[test]
fn the_music_call_and_sampler_use_the_shared_seed_range_and_defaults() {
    let request =
        TextRequest::parse(br#"{"caption":"Piano","seed":4294967295,"sampler":"ab3"}"#).unwrap();
    let music = request.music(&[1, 2]);
    assert_eq!(music.limit, 750);
    assert_eq!(music.seed, 4_294_967_296);
    assert!(music.ends.is_empty());
    let sampler = request.sampler();
    assert_eq!(
        (sampler.seed, sampler.steps, sampler.method),
        (4_294_967_295, 16, Method::Ab3)
    );
}

#[test]
fn omitted_fields_match_discovery() {
    let request = TextRequest::parse(br#"{"caption":"Piano"}"#).unwrap();
    let defaults = &describe()["operations"]["generate_audio"]["defaults"];
    assert_eq!(request.language, "zxx");
    assert!(request.lyrics.is_empty());
    assert_eq!(defaults["mode"], "text");
    assert_eq!(defaults["seed"], request.seed);
    assert_eq!(defaults["steps"], request.steps);
    assert_eq!(defaults["sampler"], serde_json::json!(request.sampler));
    assert_eq!(defaults["bpm"], request.bpm);
    assert_eq!(defaults["keyscale"], request.keyscale);
    assert_eq!(defaults["timesignature"], request.timesignature);
    assert_eq!(defaults["duration_seconds"], request.frames / 25);
    let options = &describe()["operations"]["generate_audio"]["options"];
    assert_eq!(
        options["dit_precision"]["default"],
        serde_json::json!(request.dit_precision)
    );
    assert_eq!(options["low_vram"]["default"], request.low_vram);
}

#[test]
fn dit_precision_and_low_vram_are_independent() {
    let chosen = |options: &str| {
        let json = format!(r#"{{"caption":"Piano",{options}}}"#);
        let request = TextRequest::parse(json.as_bytes()).unwrap();
        (request.dit_precision, request.low_vram)
    };
    assert_eq!(
        chosen(r#""dit_precision":"4-bit""#),
        (DitPrecision::Bits4, false)
    );
    assert_eq!(chosen(r#""low_vram":true"#), (DitPrecision::Bf16, true));
    assert_eq!(
        chosen(r#""low_vram":true,"dit_precision":"8-bit""#),
        (DitPrecision::Bits8, true)
    );
}

#[test]
fn every_exact_frame_count_round_trips_without_rounding() {
    for frames in 1..=768 {
        let hundredths = frames * 4;
        let seconds = format!("{}.{:02}", hundredths / 100, hundredths % 100);
        for value in [seconds, format!("{hundredths}e-2")] {
            let json = format!(r#"{{"caption":"Piano","duration_seconds":{value}}}"#);
            assert_eq!(TextRequest::parse(json.as_bytes()).unwrap().frames, frames);
        }
    }
}

#[test]
fn line_endings_are_normalized_before_counting_bytes() {
    let data = serde_json::json!({"caption": "é".repeat(1999), "lyrics":"\r\nA", "language":"no"});
    let request = TextRequest::parse(data.to_string().as_bytes()).unwrap();
    assert_eq!(request.lyrics, "\nA");
    assert!(request.music_prompt().contains("language: 'no'\n"));
    assert!(request.conditions().lyrics.starts_with("# Languages\nno\n"));
}

#[test]
fn formatted_conditions_use_their_own_tokenizer_and_never_truncate() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let language = root.join("lm-mlx-4bit");
    let dit = root.join("dit/tokenizer");
    for (folder, piano_id) in [(&language, 4), (&dit, 5)] {
        std::fs::create_dir_all(folder).unwrap();
        let tokenizer = serde_json::json!({
            "pre_tokenizer": {"type": "WhitespaceSplit"},
            "model": {"type": "WordLevel", "unk_token": "?", "vocab": {
                "?": 0, "<|endoftext|>": 1, "<|im_end|>": 2, "</think>": 3,
                "piano": piano_id, "<|00000|>": 6, "<|32767|>": 32773
            }}
        });
        std::fs::write(folder.join("tokenizer.json"), tokenizer.to_string()).unwrap();
    }
    let model = Checkpoint {
        root,
        language,
        bits: 4,
    };
    let mut request = TextRequest::read("examples/piano.json").unwrap();
    let inputs = Inputs::encode(&model, &request).unwrap();
    assert!(inputs.prompt.contains(&4));
    assert!(inputs.caption.contains(&5));
    request.caption = "piano ".repeat(512);
    let error = Inputs::encode(&model, &request).err().unwrap();
    assert_eq!(serde_json::json!(error)["field"], "caption");
    request.caption = "piano".into();
    request.lyrics = "a ".repeat(2048);
    let error = Inputs::encode(&model, &request).err().unwrap();
    assert_eq!(serde_json::json!(error)["field"], "lyrics");
}

#[test]
fn the_report_matches_the_wav_and_a_late_writer_keeps_its_file() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.wav");
    let prepare = || Output::prepare(path.to_str().unwrap()).unwrap();
    let early = prepare();
    let audio = vec![0.0; 3840];
    let report = prepare().write(&audio, 1).unwrap();
    let wav = std::fs::read(&path).unwrap();
    assert_eq!(report["operation"], "generate_audio");
    assert_eq!(report["mode"], "text");
    assert_eq!(report["status"], "draft");
    assert_eq!(report["device"], "Metal");
    assert_eq!(report["encoding"], "s24le");
    assert_eq!(report["sample_frames"], 1920);
    assert_eq!(report["sample_rate_hz"], 48000);
    assert_eq!(report["channels"], 2);
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[20..24], &[1, 0, 2, 0]);
    assert_eq!(&wav[24..28], &48000_u32.to_le_bytes());
    assert_eq!(&wav[34..36], &[24, 0]);
    assert_eq!(wav.len(), 44 + 1920 * 6);
    assert!(early.write(&vec![0.1; 3840], 1).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), wav);
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    let control = std::fs::File::create(dir.path().join("control")).unwrap();
    assert_eq!(
        path.metadata().unwrap().permissions().mode(),
        control.metadata().unwrap().permissions().mode()
    );
}

#[test]
fn incomplete_or_non_finite_samples_leave_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.wav");
    let write = |samples: &[f32]| {
        Output::prepare(path.to_str().unwrap())
            .unwrap()
            .write(samples, 1)
    };
    assert!(matches!(
        write(&[]).unwrap_err().code,
        Code::InferenceFailed
    ));
    assert!(matches!(
        write(&vec![f32::NAN; 3840]).unwrap_err().code,
        Code::OutputFailed
    ));
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}

/// MLX reads weight files on the stream of an enclosing scope, or else on its CPU stream.
#[test]
fn generation_reads_weights_outside_the_scope_of_the_device_probe() {
    let probe = Stream::new_with_device(&Device::cpu());
    let reads = device::after_probe(&probe, Stream::thread_local_or_cpu).unwrap();
    assert!(reads != probe && reads == Stream::cpu());
}
