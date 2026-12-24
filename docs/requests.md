# ONE CLI · Draft

This engine follows the [ONE CLI](https://github.com/OpenNativeEngines/spec/blob/edfc58e96f7b281e605899f907067148c6bd28d2/docs/cli.md)
and [text request](https://github.com/OpenNativeEngines/spec/blob/edfc58e96f7b281e605899f907067148c6bd28d2/docs/generate-audio.md)
drafts. Each command writes one JSON object to stdout. Use the exit status
and JSON fields together.

```sh
engine=target/debug/flash-mlx
"$engine" describe
"$engine" check --request examples/piano.json
```

`describe` lists the build's capabilities. The static check above reads only
the request and returns
`{"available":null,"device":null,"model_verified":false,"request_check":"static"}`.

## Local checks and generation

The following commands require Metal. Set `model` to an existing local
checkpoint. Each generation needs its own `--draft` flag and a fresh output
path in an existing writable directory.

```sh
model=/absolute/path/to/checkpoint
"$engine" check
"$engine" check --device Metal --model "$model"
"$engine" check --model "$model" --request examples/piano.json
"$engine" generate_audio --draft --model "$model" --request examples/piano.json --output piano.wav
```

- A device check runs a small computation on `Metal`, the sole supported device.
  There is no CPU fallback. A request with `--device` alone stays `static`.
- With `--model`, the engine verifies local file sizes and hashes against the
  [pinned catalog](../src/one/checkpoint/catalog.rs). This reads all required
  files and never downloads them. Use the root containing `drafter/`, `dit/`,
  `decoder/` and **exactly one** of `lm-mlx-4bit/` or `lm-mlx-8bit/`.
- Only `request_check: "verified"` means the request, formatted tokenizer
  inputs, model and device passed together. Checks never generate audio or
  guarantee enough memory for inference. Generation repeats these checks.

The model variant sets the language model, drafter and both text encoders
together to **4-bit** or **8-bit**. The decoder uses FP16 convolutions and an
FP32 inverse STFT. Omit `language_model_quantization`. The engine rejects it
because these parts cannot be selected separately. Replay, latent export,
progress and cancellation are outside this draft.

## DiT precision and Low VRAM

Both are optional request fields and independent of each other.

| Field | Name | Values | Default |
| --- | --- | --- | --- |
| `dit_precision` | DiT precision | `"BF16"`, `"8-bit"`, `"4-bit"` | `"BF16"` |
| `low_vram` | Low VRAM | `false`, `true` | `false` |

- **DiT precision** is separate from the model variant and from `--bits`.
  The checkpoint stores BF16. For 8-bit and 4-bit, the engine quantizes the
  bias-free matrices of the 24 DiT layers while loading. The same seed gives
  different audio with each precision.
- **Low VRAM** releases the DiT before the decoder loads. It does not change
  the audio. Every generation already releases the language model and drafter
  before rendering, with or without this option.

Measured once per row on an M5 Pro with 64 GB, using the piano example and
the 8-bit model variant. Memory is the peak footprint of the process.

| DiT precision | Low VRAM off | Low VRAM on |
| --- | --- | --- |
| BF16 | 7.07 GB | 6.27 GB |
| 8-bit | 6.27 GB | Not measured |
| 4-bit | 6.27 GB | 6.27 GB |

At 6.27 GB, loading the language model and drafter sets the peak. With 4-bit
DiT precision, Low VRAM therefore did not lower it further.

## Text input and WAV

Use a single UTF-8 JSON object up to 4 MiB. The [piano example](../examples/piano.json)
matches the [Vulkan reference](https://github.com/OpenNativeEngines/ace-music-flash/blob/e7c507fe401262098e96adc219d119c42837139f/examples/piano.json)
byte for byte. It requests a fixed ten-second plan at 84 BPM in D minor with
seed 42, or 250 music frames and 480,000 stereo sample frames.

| Field | Accepted values | Default |
| --- | --- | --- |
| `mode`, `caption` | `"text"`, nonblank caption | Text mode, caption required |
| `lyrics`, `language` | Two lowercase ASCII letters with lyrics, `"zxx"` for instrumentals | Empty lyrics, `"zxx"` |
| `duration_seconds` | 0.04–30.72 in exact steps of 0.04 | 30 |
| `bpm`, `timesignature` | Integers 1–300 and 1–16 | 120 and 4 |
| `keyscale` | One line, 1–32 UTF-8 bytes | `"C major"` |
| `seed`, `steps` | Integers 0–4294967295 and 1–64 | 0 and 16 |
| `sampler` | `"midpoint"`, `"euler"`, `"ab3"` | `"midpoint"` |

Caption and lyrics share 4,000 UTF-8 bytes after line-ending normalization.
The formatted conditions must fit 512 caption and 2,048 lyric tokens.
The language prompt and music together must fit 24,576 tokens. No rounding,
truncation or automatic planning is applied. MLX writes stereo 48 kHz WAV
with signed 24-bit PCM (`s24le`). The pinned Vulkan build uses `f32le`.

The engine stages the WAV in the output directory and publishes it without
overwriting existing files. On volumes without exclusive rename or hard
links, it creates the destination exclusively and copies the WAV. The file
can be visible during this copy. Wait for a successful report before reading it.

Failures include `available: false` and an `error` with `code`, `field`, `message`
and `hint`. Exit 2 covers syntax, opt-in and unsupported choices, 3 the
device, 4 missing or invalid models, 5 output and 6 inference.
Malformed options are `invalid_request`. Valid but unavailable choices are
`unsupported_option`.

## Existing desktop CLI

The separate desktop interface keeps `serve` and the one-shot form
`flash-mlx --models DIR --bits 4 --request song.json --out song.wav --report report.json`.
It uses the original planning protocol, `duration`, a string meter and a
required 64-bit seed. Its `--bits` selects 4 or 8 for the coupled components
above. Both forms accept `--dit-precision BF16|8-bit|4-bit`. Only `serve`
accepts `--low-vram true|false`, because it otherwise keeps all models loaded
between songs. Send ONE requests only to the draft commands.
