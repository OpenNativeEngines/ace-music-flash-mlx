use super::error::{Code, Failure, Result};
use super::fields::Fields;
use crate::solver::Method;
use std::{fs::File, io::Read, path::Path};

pub(super) const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
pub(super) const MAX_TEXT_BYTES: usize = 4000;
pub(super) const MAX_STEPS: u32 = 64;
const FILE_HINT: &str = "Supply a local UTF-8 JSON object up to 4 MiB.";

pub(super) struct TextRequest {
    pub caption: String,
    pub lyrics: String,
    pub language: String,
    pub frames: usize,
    pub bpm: u32,
    pub keyscale: String,
    pub timesignature: u32,
    pub seed: u32,
    pub steps: u32,
    pub sampler: Method,
}

impl TextRequest {
    pub fn read(path: &str) -> Result<Self> {
        let path = Path::new(path);
        let metadata = path.metadata().map_err(file_error)?;
        if !metadata.is_file() {
            return Err(Code::InvalidRequest.error(
                "--request",
                "Invalid request file.",
                FILE_HINT,
            ));
        }
        let mut data = Vec::new();
        File::open(path)
            .map_err(file_error)?
            .take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut data)
            .map_err(file_error)?;
        Self::parse(&data)
    }

    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() as u64 > MAX_FILE_BYTES {
            return Err(Code::InvalidRequest.error("--request", "Request too large.", FILE_HINT));
        }
        let mut fields = Fields::parse(data).map_err(|error| {
            Code::InvalidRequest.error("--request", error.to_string(), FILE_HINT)
        })?;
        match fields.text("mode", "text")?.as_str() {
            "text" => {}
            "replay" => {
                return Err(Code::UnsupportedOption.error(
                    "mode",
                    "Replay is unavailable.",
                    "Use text mode.",
                ))
            }
            _ => return Err(Code::InvalidRequest.error("mode", "Unknown mode.", "Use text mode.")),
        }
        let duration = fields.raw("duration_seconds").unwrap_or("30");
        let frames = frames(duration).ok_or_else(|| {
            Code::InvalidRequest.error(
                "duration_seconds",
                "The duration must be a whole number of music frames.",
                "Use a multiple of 0.04 seconds from 0.04 through 30.72.",
            )
        })?;
        let request = Self {
            caption: fields.text("caption", "")?,
            lyrics: fields.text("lyrics", "")?,
            language: fields.text("language", "zxx")?,
            frames,
            bpm: fields.integer("bpm", 120, 1..=300)?,
            keyscale: fields.text("keyscale", "C major")?,
            timesignature: fields.integer("timesignature", 4, 1..=16)?,
            seed: fields.integer("seed", 0, 0..=u32::MAX)?,
            steps: fields.integer("steps", 16, 1..=MAX_STEPS)?,
            sampler: match fields.text("sampler", "midpoint")?.as_str() {
                "midpoint" => Method::Midpoint,
                "euler" => Method::Euler,
                "ab3" => Method::Ab3,
                _ => {
                    return Err(Code::InvalidRequest.error(
                        "sampler",
                        "Unknown sampler.",
                        "Choose midpoint, euler or ab3.",
                    ))
                }
            },
        };
        request.validate_text()?;
        check_options(fields)?;
        Ok(request)
    }

    fn validate_text(&self) -> Result<()> {
        if self.caption.trim_matches([' ', '\t', '\n']).is_empty()
            || self.caption.len() + self.lyrics.len() > MAX_TEXT_BYTES
        {
            return Err(Code::InvalidRequest.error(
                "caption",
                "Missing caption or too much text.",
                "Supply a caption and keep caption plus lyrics within 4000 UTF-8 bytes.",
            ));
        }
        if !(1..=32).contains(&self.keyscale.len()) || self.keyscale.contains('\n') {
            return Err(Code::InvalidRequest.error(
                "keyscale",
                "Invalid keyscale.",
                "Use a single line of 1 to 32 UTF-8 bytes, such as D minor.",
            ));
        }
        let valid = if self.lyrics.is_empty() {
            self.language == "zxx"
        } else {
            self.language.len() == 2 && self.language.bytes().all(|c| c.is_ascii_lowercase())
        };
        if !valid {
            return Err(Code::InvalidRequest.error(
                "language",
                "Language does not match the lyrics.",
                "Use two lowercase ASCII letters with lyrics or zxx for an instrumental.",
            ));
        }
        Ok(())
    }
}

/// A fixed setting cannot be selected, even by sending its current value.
fn check_options(mut fields: Fields<'_>) -> Result<()> {
    let dit = fields.take::<String>("dit_precision")?;
    if !matches!(dit.as_deref(), None | Some("BF16" | "8-bit" | "4-bit")) {
        return Err(Code::InvalidRequest.error(
            "dit_precision",
            "Unknown DiT precision.",
            "Choose BF16, 8-bit or 4-bit on an engine offering DiT precision.",
        ));
    }
    let low_vram = fields.take::<bool>("low_vram")?;
    let language = fields.take::<String>("language_model_quantization")?;
    if !matches!(language.as_deref(), None | Some("8-bit" | "4-bit")) {
        return Err(Code::InvalidRequest.error(
            "language_model_quantization",
            "Unknown language model quantization.",
            "Choose 8-bit or 4-bit on an engine offering independent quantization.",
        ));
    }
    fields.finish()?;
    if dit.is_some() {
        return Err(Code::UnsupportedOption.error(
            "dit_precision",
            "DiT precision is fixed at BF16.",
            "Omit dit_precision or select an engine that offers it.",
        ));
    }
    if low_vram.is_some() {
        return Err(Code::UnsupportedOption.error(
            "low_vram",
            "Low VRAM is unavailable.",
            "Omit low_vram or select an engine that offers it.",
        ));
    }
    if language.is_some() {
        return Err(Code::UnsupportedOption.error(
            "language_model_quantization",
            "The model variant also sets the drafter and text encoder precision.",
            "Omit language_model_quantization and select a directory with one MLX variant.",
        ));
    }
    Ok(())
}

/// Scale the JSON decimal to hundredths without rounding off a partial frame.
fn frames(duration: &str) -> Option<usize> {
    let (number, exponent) = match duration.split_once(['e', 'E']) {
        Some((number, power)) => (number, power.parse::<i32>().ok()?),
        None => (duration, 0),
    };
    let places = number.split_once('.').map_or(0, |(_, tail)| tail.len());
    let digits = number.replace('.', "");
    let significant = digits.trim_end_matches('0');
    let zeros = digits.len() - significant.len();
    let power = exponent.checked_add(2 + zeros as i32 - places as i32)?;
    let factor = 10usize.checked_pow(power.try_into().ok()?)?;
    let hundredths = significant.parse::<usize>().ok()?.checked_mul(factor)?;
    let frames = hundredths / 4;
    (hundredths % 4 == 0 && (1..=crate::timeline::WINDOW).contains(&frames)).then_some(frames)
}

fn file_error(error: std::io::Error) -> Failure {
    Code::InvalidRequest.error("--request", error.to_string(), FILE_HINT)
}
