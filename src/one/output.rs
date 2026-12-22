use super::{
    error::{Code, Failure, Result},
    ATTRIBUTION, DEVICE, ENCODING, REVISION,
};
use crate::{audio, model::decoder::SAMPLES_PER_FRAME};
use serde_json::{json, Value};
use std::{io::ErrorKind, path::Path};
use tempfile::NamedTempFile;

pub(super) struct Output<'a> {
    path: &'a Path,
    file: NamedTempFile,
}

fn failed(error: impl std::fmt::Display) -> Failure {
    Code::OutputFailed.error(
        "--output",
        error.to_string(),
        "Choose a fresh file in an existing writable directory.",
    )
}

impl<'a> Output<'a> {
    /// Check writability before inference. A dangling symlink is also an existing destination.
    pub fn prepare(name: &'a str) -> Result<Self> {
        let path = Path::new(name);
        match path.symlink_metadata() {
            Err(error) if error.kind() == ErrorKind::NotFound && !name.ends_with('/') => {}
            Err(error) => return Err(failed(error)),
            Ok(_) => return Err(failed("The output path already exists.")),
        }
        let directory = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let file = NamedTempFile::new_in(directory).map_err(failed)?;
        Ok(Self { path, file })
    }

    /// Publish only a complete WAV, even if another writer claimed the path during inference.
    pub fn write(self, samples: &[f32], frames: usize) -> Result<Value> {
        let sample_frames = frames * SAMPLES_PER_FRAME;
        if samples.len() != sample_frames * audio::CHANNELS {
            return Err(Code::InferenceFailed.error(
                "",
                "The decoder returned an unexpected sample count.",
                "Check the model and device diagnostics.",
            ));
        }
        audio::export(samples, || self.file.as_file().try_clone()).map_err(failed)?;
        self.file.persist_noclobber(self.path).map_err(failed)?;
        Ok(json!({
            "operation": "generate_audio", "status": "draft", "mode": "text",
            "revision": REVISION, "device": DEVICE, "encoding": ENCODING,
            "music_tokens": frames, "sample_frames": sample_frames,
            "sample_rate_hz": audio::RATE, "channels": audio::CHANNELS,
            "attribution": ATTRIBUTION
        }))
    }
}
