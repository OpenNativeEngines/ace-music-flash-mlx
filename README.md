# ACE Music v1 Flash · MLX

Experimental native Rust engine for Apple Silicon, part of
[Open Native Engines](https://github.com/OpenNativeEngines) (ONE).
The [ONE command line](docs/requests.md) is a draft. The desktop CLI and
plug-in ABI remain available.

## Build from a checkout

Use an Apple Silicon Mac with macOS 14 or newer, native stable Rust and Cargo,
Git, CMake 3.25+, `patch` and Xcode with the macOS SDK and Metal toolchain.
If the Metal tools are missing, run `xcodebuild -downloadComponent MetalToolchain`.
Run from the repository root so Cargo reads [.cargo/config.toml](.cargo/config.toml).

```sh
xcrun --find metal
xcrun --find metallib
CARGO_BUILD_JOBS=2 CMAKE_BUILD_PARALLEL_LEVEL=2 cargo build --locked
target/debug/flash-mlx --self-test
target/debug/flash-mlx describe
target/debug/flash-mlx check --request examples/piano.json
```

The first build needs network access for Rust crates and native dependencies.
[The CMake toolchain](mlx/toolchain.cmake) fetches MLX **0.32.5** at
[`cfc675e`](https://github.com/ml-explore/mlx/tree/cfc675e9e59cb6ee29a647cf8fe87ef844eff879),
checks the archive SHA-256 and applies [two compatibility overloads](mlx/mlx-c-0.7.0.patch)
for mlx-c 0.7.0. No desktop checkout, preparation script or weights are needed.
Keep the generated `target/metal/mlx.metallib` available for Metal.
`cargo build --locked --lib` builds the Rust library and `libflash_mlx.dylib`.

## Native checks

[CI](.github/workflows/native.yml) builds on macOS ARM64, compiles Metal
kernels, checks the desktop protocol and validates the piano request above.
Run the same Rust checks locally with stable Rust, rustfmt and Clippy.

```sh
cargo fmt --check
cargo build --locked --lib --bin flash-mlx
cargo clippy --locked --all-targets -- -D warnings
bash ci/test-cpu.sh
```

The [test script](ci/test-cpu.sh) runs the library and CLI tests without
model weights or GPU execution. It skips 14 Metal tests by exact name.
`cargo test --locked` still runs them. The six ignored reference tests
require local weights and recorded fixtures. With a local checkpoint, run one
short generation per setting. It needs Metal and about three minutes.

```sh
FLASH_MODELS=/absolute/path/to/checkpoint cargo test --release --locked --test cli -- --ignored
```

[tests/precision.py](tests/precision.py) compares DiT precision and Low VRAM
in the desktop service with two full songs.

## Desktop integration

The [original import](https://github.com/rabbitfiremediacreation/music-generator-desktop/tree/5f88f6a774b4764ae4ab322d1f7af85cd4aaab70/engines/flash-mlx)
and the [last desktop sync](https://github.com/rabbitfiremediacreation/music-generator-desktop/tree/fa190caaedbe7aad77683075a8a307ba161e75de/engines/flash-mlx)
expose `music_generator_engine_main_v1`. The engine's `--self-test` prints `flash-mlx/1`.
The sandboxed app owns its bookmark access and must supply its bridge when
building the plug-in. Only the dynamic library links this object.

```sh
FLASH_MLX_SANDBOX_BRIDGE=/absolute/path/to/engine-sandbox.mm cargo build --locked --lib
```

The standalone build has no app sandbox bridge. The app remains responsible
for entitlements, signing and packaging.

## Source and weights

See [LICENSE](LICENSE) (Apache-2.0) and [NOTICE](NOTICE) for the runtime and
third-party attributions. Obtain weights separately from
[ACE Music](https://acemusic.ai) under the publisher's model terms.
Any approval for Music Generator Desktop applies to that app only.
