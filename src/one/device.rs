use super::{
    error::{Code, Result},
    DEVICE,
};
use mlx_rs::{ops, with_stream, Device, Dtype, Stream};

/// Require a completed Metal operation before `work`.
pub(super) fn run<T>(name: &str, work: impl FnOnce() -> T) -> Result<T> {
    if name != DEVICE {
        return Err(Code::DeviceUnavailable.error(
            "--device",
            format!("This engine cannot use {name}."),
            "Choose Metal on an Apple Silicon Mac.",
        ));
    }
    metal()
        .and_then(|stream| after_probe(&stream, work))
        .map_err(|error| {
            Code::DeviceUnavailable.error(
                "--device",
                format!("Metal probe failed. {error}"),
                "Check access to Metal and mlx.metallib.",
            )
        })
}

fn metal() -> anyhow::Result<Stream> {
    Ok(Stream::try_default_on_device(&Device::gpu())?)
}

/// Only the probe runs in the scope of `stream`. `work` uses MLX's defaults, which compute on
/// Metal and read weight files on the CPU. A Metal scope around both would break the reads.
pub(super) fn after_probe<T>(stream: &Stream, work: impl FnOnce() -> T) -> anyhow::Result<T> {
    let sum = with_stream(stream, || ops::ones_dtype(&[4], Dtype::Int32)?.sum(false))?;
    anyhow::ensure!(
        sum.try_item_exact::<i32>()? == 4,
        "Unexpected compute result"
    );
    Ok(work())
}
