use super::{
    error::{Code, Failure, Result},
    ATTRIBUTION, DEVICE, ENCODING, REVISION,
};
use crate::{audio, model::decoder::SAMPLES_PER_FRAME};
use serde_json::{json, Value};
use std::{
    fs::{self, File, Permissions},
    io::{self, ErrorKind, Seek},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
};
use tempfile::{Builder, NamedTempFile, PersistError};

#[cfg(test)]
mod tests;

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
        let file = Builder::new()
            .permissions(Permissions::from_mode(0o666))
            .tempfile_in(directory)
            .map_err(failed)?;
        Ok(Self { path, file })
    }

    /// Finish the WAV before publishing it. Never overwrite a file created during inference.
    pub fn write(self, samples: &[f32], frames: usize) -> Result<Value> {
        let sample_frames = frames * SAMPLES_PER_FRAME;
        if samples.len() != sample_frames * audio::CHANNELS {
            return Err(Code::InferenceFailed.error(
                None,
                "The decoder returned an unexpected sample count.",
                "Check the model and device diagnostics.",
            ));
        }
        audio::export(samples, || self.file.as_file().try_clone()).map_err(failed)?;
        self.file
            .persist_noclobber(self.path)
            .or_else(|error| copy_if_unsupported(self.path, error))
            .map_err(failed)?;
        Ok(json!({
            "operation": "generate_audio", "status": "draft", "mode": "text",
            "revision": REVISION, "device": DEVICE, "encoding": ENCODING,
            "music_tokens": frames, "sample_frames": sample_frames,
            "sample_rate_hz": audio::RATE, "channels": audio::CHANNELS,
            "attribution": ATTRIBUTION
        }))
    }
}

/// Some volumes support neither exclusive rename nor hard links. Copy from the open
/// file so an unsupported operation cannot discard the completed render.
fn copy_if_unsupported(path: &Path, failure: PersistError) -> io::Result<File> {
    let PersistError { mut file, error } = failure;
    if !matches!(
        error.kind(),
        ErrorKind::Unsupported | ErrorKind::PermissionDenied | ErrorKind::InvalidInput
    ) {
        return Err(error);
    }
    file.rewind()?;
    write_new(path, |out| io::copy(&mut file, out).map(|_| ()))
}

/// A copy can be visible while it is written. On failure, only remove our own partial file.
fn write_new(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<File> {
    let mut out = File::create_new(path)?;
    if let Err(error) = write(&mut out).and_then(|_| out.sync_all()) {
        if let (Ok(own), Ok(current)) = (out.metadata(), path.symlink_metadata()) {
            if (own.dev(), own.ino()) == (current.dev(), current.ino()) {
                let _ = fs::remove_file(path);
            }
        }
        return Err(error);
    }
    Ok(out)
}
