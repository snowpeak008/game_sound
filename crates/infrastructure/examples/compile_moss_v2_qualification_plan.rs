use std::{env, fs, path::PathBuf};

use serde::Serialize;
use timbre_application::{
    SFX_STAGE_A_SUITE_SHA256, SfxCategory, SfxNativeCaptionProfileV1,
    SfxProductionMasteringProfile, SfxQualificationPreparationService, canonical_sha256,
};
use timbre_infrastructure::sfx_provider_adapter::{
    compile_moss_v2_diagnostic_prompt, compile_sfx_native_caption_candidates,
};

const MODEL_REVISION: &str = "e35df4d82fbe87fcd5d14e5d100e349c0c3c076d";
const SOURCE_REVISION: &str = "58b20a0d5fcc6766658d50967a90a9d890009a46";
const SEEDS: [u32; 3] = [104_729, 130_363, 155_921];

#[derive(Serialize)]
struct QualificationPlan {
    schema_version: &'static str,
    plan_id: &'static str,
    compiler_version: &'static str,
    suite_sha256: &'static str,
    model_revision: &'static str,
    source_revision: &'static str,
    steps: u32,
    cfg_milli: u32,
    sigma_shift_milli: u32,
    expected_trial_count: usize,
    allow_seed_extension: bool,
    human_review_required: bool,
    qualification_granted: bool,
    cases: Vec<QualificationCase>,
}

#[derive(Serialize)]
struct QualificationCase {
    trial_id: String,
    ordinal: usize,
    category: SfxCategory,
    scenario_id: String,
    intent_sha256: String,
    prompt_profile: &'static str,
    prompt_text: String,
    prompt_sha256: String,
    evaluation_positive_caption: String,
    confuser_captions: Vec<String>,
    seed: u32,
    duration_ms: u32,
    mastering_profile: SfxProductionMasteringProfile,
    human_review_required: bool,
    qualification_granted: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("usage: compile_moss_v2_qualification_plan <absolute-output-json>")?;
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute file".into());
    }
    let parent = output.parent().ok_or("output has no parent")?;
    if !parent.is_dir() {
        return Err("output parent must already exist".into());
    }

    let service = SfxQualificationPreparationService::from_embedded_suite()?;
    let mut cases = Vec::with_capacity(24);
    for scenario in service
        .suite()
        .categories
        .iter()
        .flat_map(|group| &group.scenarios)
    {
        let prompt_text = compile_moss_v2_diagnostic_prompt(&scenario.intent).map_err(|error| {
            std::io::Error::other(format!(
                "MOSS prompt compiler: {}: {}",
                error.code, error.message
            ))
        })?;
        let evaluation = compile_sfx_native_caption_candidates(&scenario.intent)
            .map_err(|error| {
                std::io::Error::other(format!(
                    "evaluation caption compiler: {}: {}",
                    error.code, error.message
                ))
            })?
            .into_iter()
            .find(|candidate| candidate.profile == SfxNativeCaptionProfileV1::NaturalSfxCaption)
            .ok_or("natural evaluation caption is missing")?;
        for seed in SEEDS {
            let ordinal = cases.len() + 1;
            cases.push(QualificationCase {
                trial_id: format!("moss-v2-trial-{ordinal:02}"),
                ordinal,
                category: scenario.intent.category,
                scenario_id: scenario.scenario_id.clone(),
                intent_sha256: canonical_sha256(&scenario.intent)?,
                prompt_profile: "moss_natural_event_v1",
                prompt_sha256: canonical_sha256(&prompt_text)?,
                prompt_text: prompt_text.clone(),
                evaluation_positive_caption: evaluation.evaluation_positive_caption.clone(),
                confuser_captions: evaluation.confuser_captions.clone(),
                seed,
                duration_ms: scenario.intent.design.temporal.target_ms,
                mastering_profile: scenario.intent.mastering_profile,
                human_review_required: false,
                qualification_granted: false,
            });
        }
    }
    if cases.len() != 24 {
        return Err("MOSS qualification plan must contain exactly 24 cases".into());
    }
    let plan = QualificationPlan {
        schema_version: "1.0.0",
        plan_id: "sfx-moss-v2-qualification-v1",
        compiler_version: "moss-natural-event-compiler-v1",
        suite_sha256: SFX_STAGE_A_SUITE_SHA256,
        model_revision: MODEL_REVISION,
        source_revision: SOURCE_REVISION,
        steps: 100,
        cfg_milli: 4_000,
        sigma_shift_milli: 5_000,
        expected_trial_count: cases.len(),
        allow_seed_extension: false,
        human_review_required: false,
        qualification_granted: false,
        cases,
    };
    fs::write(output, serde_json::to_vec_pretty(&plan)?)?;
    Ok(())
}
