//! Generate a complete music window using the existing MLX models, without a desktop session.

use super::{checkpoint::Checkpoint, inputs::Inputs, request::TextRequest};
use crate::{
    model::{
        dit::{Condition, Sampler},
        drafter::Drafter,
        language::LanguageModel,
        precision::DitPrecision,
    },
    render::{Renderer, Sink, Take},
    rounds::{Call, Scope, Speculator, Stage},
    sampling,
    stages::MUSIC_DRAFT,
    timeline::Timeline,
};
use anyhow::{ensure, Result};
use mlx_rs::memory;

impl TextRequest {
    pub fn music<'a>(&self, prompt: &'a [u32]) -> Call<'a> {
        Call {
            prompt,
            earlier: &[],
            sampling: sampling::MUSIC,
            limit: self.frames,
            seed: u64::from(self.seed) + 1,
            ends: &[],
        }
    }

    pub fn sampler(&self) -> Sampler {
        Sampler {
            method: self.sampler,
            seed: u64::from(self.seed),
            steps: self.steps,
            guidance: crate::default_guidance(),
        }
    }
}

/// Restrict both heads to music IDs. No stop token can shorten the requested duration.
fn codes(model: &Checkpoint, request: &TextRequest, inputs: &Inputs) -> Result<Vec<u32>> {
    let language = LanguageModel::open(&model.language, None)?;
    let drafter = Drafter::open(&model.root.join("drafter"), model.bits)?;
    let stage = Stage {
        scope: Scope::rows(&language, &drafter, inputs.music.clone().collect())?,
        draft: MUSIC_DRAFT,
    };
    let writer = Speculator {
        model: &language,
        drafter: &drafter,
    };
    let mut codes = Vec::with_capacity(request.frames);
    writer.write(&stage, &request.music(&inputs.prompt), |ids| {
        for id in ids {
            ensure!(inputs.music.contains(id), "Invalid music token");
            codes.push(id - inputs.music.start);
        }
        Ok(false)
    })?;
    ensure!(codes.len() == request.frames, "Incomplete music window");
    Ok(codes)
}

pub(super) fn generate(
    model: &Checkpoint,
    request: &TextRequest,
    inputs: Inputs,
) -> Result<Vec<f32>> {
    memory::set_cache_limit(crate::CACHE_LIMIT)?;
    let music = codes(model, request, &inputs)?;
    memory::clear_cache()?;
    let condition = Condition::encode(
        &model.root.join("dit"),
        inputs.caption,
        inputs.lyrics,
        model.bits,
    )?;
    let take = Take {
        music: &music,
        condition: &condition,
        sampler: &request.sampler(),
        redo: crate::default_redo(),
    };
    let mut output = Samples(Vec::new());
    Renderer::open(model.root, DitPrecision::default())?.whole(
        &take,
        &mut Timeline::default(),
        &mut output,
    )?;
    Ok(output.0)
}

/// Keep stdout reserved for the single ONE result.
struct Samples(Vec<f32>);

impl Sink for Samples {
    fn cancelled(&self) -> bool {
        false
    }

    fn rendered(&mut self, _: usize, _: usize) {}

    fn audio(&mut self, samples: &[f32], _: &Timeline) -> Result<()> {
        self.0.extend_from_slice(samples);
        Ok(())
    }
}
