//! The ONE draft is separate from the desktop protocol and its progress stream.

mod checkpoint;
mod describe;
mod device;
mod error;
mod fields;
mod generate;
mod inputs;
mod options;
mod output;
mod request;
#[cfg(test)]
mod tests;

use checkpoint::Checkpoint;
use error::{Code, Result};
use inputs::Inputs;
use options::Options;
use request::TextRequest;
use serde_json::{json, Value};

const DEVICE: &str = "Metal";
const REVISION: &str = "24af681c6be59f85cca8213a898de2e0b854ea04";
const ENCODING: &str = "s24le";
const ATTRIBUTION: &str = "ACE Music https://acemusic.ai";

pub(super) fn cli(operation: &str, args: impl Iterator<Item = String>) -> i32 {
    match run(operation, args) {
        Ok(report) => {
            println!("{report}");
            0
        }
        Err(error) => {
            println!("{}", json!({"available": false, "error": error}));
            error.code.exit()
        }
    }
}

fn run(operation: &str, args: impl Iterator<Item = String>) -> Result<Value> {
    let options = || Options::parse(operation, args);
    match operation {
        "describe" => {
            options()?;
            Ok(describe::describe())
        }
        "check" => check(&options()?),
        "generate_audio" => generate_audio(&options()?),
        _ => Err(Code::UnsupportedOperation.error(
            "",
            format!("Unknown operation {operation}."),
            "Use describe, check or generate_audio.",
        )),
    }
}

fn check(options: &Options) -> Result<Value> {
    let request = options
        .get("--request")
        .map(TextRequest::read)
        .transpose()?;
    let device = options.get("--device");
    let model = options.get("--model").map(Checkpoint::verify).transpose()?;
    if request.is_some() && model.is_none() && device.is_none() {
        return Ok(json!({
            "available": null, "device": null, "model_verified": false, "request_check": "static"
        }));
    }
    let scope = match (&model, &request) {
        (_, None) => "unchecked",
        (None, Some(_)) => "static",
        (Some(model), Some(request)) => {
            Inputs::encode(model, request)?;
            "verified"
        }
    };
    let device = device.unwrap_or(DEVICE);
    device::probe(device)?;
    Ok(json!({
        "available": true, "device": device, "model_verified": model.is_some(), "request_check": scope
    }))
}

fn generate_audio(options: &Options) -> Result<Value> {
    let model = options.required("--model")?;
    let request = options.required("--request")?;
    let output = options.required("--output")?;

    let request = TextRequest::read(request)?;
    let output = output::Output::prepare(output)?;
    let model = Checkpoint::verify(model)?;
    let inputs = Inputs::encode(&model, &request)?;
    let stream = device::probe(options.get("--device").unwrap_or(DEVICE))?;
    let samples = mlx_rs::with_stream(&stream, || generate::generate(&model, &request, inputs))
        .map_err(|error| {
            Code::InferenceFailed.error(
                "",
                format!("{error:#}"),
                "Check the model and available device resources.",
            )
        })?;
    output.write(&samples, request.frames)
}
