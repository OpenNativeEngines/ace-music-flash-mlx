//! A fixed plan for ONE. The desktop path lets the model plan and stop on its own.

use super::{
    checkpoint::Checkpoint,
    error::{Code, Failure, Result},
    request::TextRequest,
};
use crate::{
    condition::Texts,
    model::{
        dit::{CAPTION_LIMIT, LYRICS_LIMIT},
        language::CONTEXT,
    },
    plan::{self, Plan},
    tokens::Text,
};
use serde_json::json;
use std::{ops::Range, path::Path};
use tokenizers::Tokenizer;

pub(super) struct Inputs {
    pub prompt: Vec<u32>,
    pub music: Range<u32>,
    pub caption: Vec<u32>,
    pub lyrics: Vec<u32>,
}

/// Check the exact formatted inputs once, then pass the same IDs to inference.
impl Inputs {
    pub fn encode(model: &Checkpoint, request: &TextRequest) -> Result<Self> {
        let text = Text::from_tokenizer(tokenizer(&model.language)?).map_err(invalid_tokenizer)?;
        let prompt = text
            .encode(&request.music_prompt())
            .map_err(invalid_tokenizer)?;
        let music = text.music();
        drop(text);
        if prompt.len() + request.frames > CONTEXT {
            return Err(Code::InvalidRequest.error(
                "caption",
                "The prompt and music exceed the language model context.",
                "Shorten the caption or lyrics, or reduce duration_seconds.",
            ));
        }
        let encoder = tokenizer(&model.root.join("dit/tokenizer"))?;
        let conditions = request.conditions();
        let encode = |name: &str, text: &str, limit: usize| {
            let tokens = encoder
                .encode_fast(text, false)
                .map_err(invalid_tokenizer)?;
            if tokens.len() > limit {
                return Err(Code::InvalidRequest.error(
                    name,
                    format!("The formatted {name} exceeds {limit} tokens."),
                    "Shorten the text to fit the encoder.",
                ));
            }
            Ok(tokens.get_ids().to_vec())
        };
        Ok(Self {
            prompt,
            music,
            caption: encode("caption", &conditions.caption, CAPTION_LIMIT)?,
            lyrics: encode("lyrics", &conditions.lyrics, LYRICS_LIMIT)?,
        })
    }
}

fn tokenizer(directory: &Path) -> Result<Tokenizer> {
    let mut tokenizer =
        Tokenizer::from_file(directory.join("tokenizer.json")).map_err(invalid_tokenizer)?;
    tokenizer.with_truncation(None).map_err(invalid_tokenizer)?;
    tokenizer.with_padding(None);
    Ok(tokenizer)
}

fn invalid_tokenizer(error: impl std::fmt::Display) -> Failure {
    Code::ModelInvalid.error(
        "--model",
        format!("Tokenizer failed. {error}"),
        "Check the language and DiT tokenizer files.",
    )
}

impl TextRequest {
    fn lyrics(&self) -> &str {
        if self.lyrics.is_empty() {
            plan::INSTRUMENTAL
        } else {
            &self.lyrics
        }
    }

    fn seconds(&self) -> f64 {
        self.frames as f64 / plan::TOKENS_PER_SECOND
    }

    /// The prompt ends immediately before the first music token. JSON quotes protect YAML scalars.
    pub fn music_prompt(&self) -> String {
        let user = plan::user_message(&self.caption, self.lyrics());
        let chat = plan::chat(&user, false);
        let language = match self.language.as_str() {
            "no" => "'no'",
            code => code,
        };
        format!(
            "{chat}<think>\nbpm: {}\ncaption: {}\nduration: {}\nkeyscale: {}\nlanguage: {language}\ntimesignature: {}\n</think>\n\n",
            self.bpm, json!(self.caption), self.seconds(), json!(self.keyscale), self.timesignature,
        )
    }

    pub fn conditions(&self) -> Texts {
        let plan = Plan {
            bpm: Some(self.bpm.to_string()),
            timesignature: Some(self.timesignature.to_string()),
            keyscale: Some(self.keyscale.clone()),
            duration: self.seconds(),
            ..Plan::default()
        };
        Texts::with_language(&plan, &self.caption, self.lyrics(), &self.language)
    }
}
