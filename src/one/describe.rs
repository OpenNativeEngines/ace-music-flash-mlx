use super::{request, ATTRIBUTION, DEVICE, ENCODING, REVISION};
use crate::{
    audio,
    model::{dit, language, precision::DitPrecision},
    plan, timeline,
};
use serde_json::{json, Value};

pub(super) fn describe() -> Value {
    json!({
        "engine": "ace-music-flash-mlx",
        "backend": "mlx",
        "target": "macos-arm64",
        "model": {
            "id": "ACE-Music/ACE-Music-V1-Flash", "revision": REVISION,
            "precision": {
                "language_model": {"lm-mlx-4bit": "4-bit", "lm-mlx-8bit": "8-bit"},
                "drafter": {"same_as": "language_model"},
                "text_encoders": {"same_as": "language_model"},
                "dit": {"stored": "BF16", "option": "dit_precision"},
                "decoder": {"convolutions": "FP16", "inverse_stft": "FP32"}
            }
        },
        "default_device": DEVICE,
        "checks": {"device": "draft", "model": "draft", "request": "draft"},
        "operations": {"generate_audio": {
            "status": "draft", "opt_in": true, "opt_in_flag": "--draft",
            "required_options": ["--model", "--request", "--output"],
            "optional_options": ["--device"],
            "modes": {"text": {
                "required": ["caption"],
                "required_with_lyrics": ["language"],
                "optional": ["lyrics", "language", "bpm", "keyscale", "timesignature", "duration_seconds"]
            }},
            "defaults": {
                "mode": "text", "seed": 0, "steps": 16, "sampler": "midpoint",
                "duration_seconds": 30, "bpm": 120, "keyscale": "C major", "timesignature": 4
            },
            "samplers": ["midpoint", "euler", "ab3"],
            "limits": {
                "frames_per_second": plan::TOKENS_PER_SECOND as usize, "max_frames": timeline::WINDOW,
                "max_prompt_ids": dit::CAPTION_LIMIT, "max_lyric_ids": dit::LYRICS_LIMIT,
                "max_context_tokens": language::CONTEXT, "max_text_bytes": request::MAX_TEXT_BYTES,
                "max_request_bytes": request::MAX_FILE_BYTES, "max_steps": request::MAX_STEPS,
                "min_seed": 0, "max_seed": u32::MAX
            },
            "options": {
                "dit_precision": {
                    "name": "DiT precision", "status": "draft",
                    "values": [DitPrecision::Bf16, DitPrecision::Bits8, DitPrecision::Bits4],
                    "default": DitPrecision::default()
                },
                "low_vram": {
                    "name": "Low VRAM", "status": "draft",
                    "values": [false, true], "default": false
                }
            },
            "output": {
                "format": "wav", "encoding": ENCODING,
                "sample_rate_hz": audio::RATE, "channels": audio::CHANNELS
            }
        }},
        "attribution": ATTRIBUTION
    })
}
