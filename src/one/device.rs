use super::{
    error::{Code, Result},
    DEVICE,
};
use mlx_rs::{ops, with_stream, Device, Dtype, Stream};

/// Open the same stream used for generation and require a completed Metal operation.
pub(super) fn probe(name: &str) -> Result<Stream> {
    if name != DEVICE {
        return Err(Code::DeviceUnavailable.error(
            "--device",
            format!("This engine cannot use {name}."),
            "Choose Metal on an Apple Silicon Mac.",
        ));
    }
    metal().map_err(|error| {
        Code::DeviceUnavailable.error(
            "--device",
            format!("Metal probe failed. {error}"),
            "Check access to Metal and mlx.metallib.",
        )
    })
}

fn metal() -> anyhow::Result<Stream> {
    let stream = Stream::try_default_on_device(&Device::gpu())?;
    let sum = with_stream(&stream, || ops::ones_dtype(&[4], Dtype::Int32)?.sum(false))?;
    anyhow::ensure!(
        sum.try_item_exact::<i32>()? == 4,
        "Unexpected compute result"
    );
    Ok(stream)
}
