use std::{env, fs, path::PathBuf};

use serde::Serialize;
use timbre_application::{
    SFX_STAGE_A_PLAN_SHA256, SFX_STAGE_A_SUITE_SHA256, SfxCategory, SfxProductionMasteringProfile,
    SfxPromptStrategy, SfxQualificationPreparationService, canonical_sha256,
};
use timbre_infrastructure::sfx_provider_adapter::compile_sfx_stage_a_diagnostic_prompt;

#[derive(Serialize)]
struct RunPlan<'a> {
    schema_version: &'static str,
    run_plan_id: &'static str,
    suite_id: &'a str,
    suite_sha256: &'static str,
    plan_id: &'a str,
    plan_sha256: &'static str,
    runtime_profile_id: &'static str,
    runtime_profile_sha256: &'static str,
    steps: u32,
    cfg_milli: u32,
    expected_trial_count: usize,
    allow_seed_extension: bool,
    real_run_authorized: bool,
    qualification_granted: bool,
    cases: Vec<RunCase>,
}

#[derive(Serialize)]
struct RunCase {
    trial_id: String,
    ordinal: usize,
    category: SfxCategory,
    scenario_id: String,
    intent_sha256: String,
    prompt_strategy: SfxPromptStrategy,
    prompt_text: String,
    prompt_sha256: String,
    negative_prompt: Option<String>,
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
        .ok_or("usage: compile_sfx_stage_a_run_plan <absolute-output-json>")?;
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute file".into());
    }
    let parent = output.parent().ok_or("output has no parent")?;
    if !parent.is_dir() {
        return Err("output parent must already exist".into());
    }

    let service = SfxQualificationPreparationService::from_embedded_suite()?;
    let mut cases = Vec::with_capacity(service.internal_plan().trials.len());
    for trial in &service.internal_plan().trials {
        let scenario = service
            .suite()
            .categories
            .iter()
            .flat_map(|group| &group.scenarios)
            .find(|scenario| scenario.scenario_id == trial.scenario_id)
            .ok_or("compiled trial references an unknown scenario")?;
        let prompt_text =
            compile_sfx_stage_a_diagnostic_prompt(&scenario.intent, trial.prompt_strategy)
                .map_err(|error| {
                    std::io::Error::other(format!(
                        "compile Stage A diagnostic prompt ({}): {}",
                        error.code, error.message
                    ))
                })?;
        let prompt_sha256 = canonical_sha256(&prompt_text)?;
        cases.push(RunCase {
            trial_id: trial.trial_id.clone(),
            ordinal: trial.ordinal,
            category: trial.category,
            scenario_id: trial.scenario_id.clone(),
            intent_sha256: trial.intent_sha256.clone(),
            prompt_strategy: trial.prompt_strategy,
            prompt_text,
            prompt_sha256,
            negative_prompt: None,
            seed: trial.seed,
            duration_ms: scenario.intent.design.temporal.target_ms,
            mastering_profile: scenario.intent.mastering_profile,
            human_review_required: true,
            qualification_granted: false,
        });
    }
    let run_plan = RunPlan {
        schema_version: "1.0.0",
        run_plan_id: "sfx-stage-a-sa3-run-plan-v1",
        suite_id: &service.suite().suite_id,
        suite_sha256: SFX_STAGE_A_SUITE_SHA256,
        plan_id: &service.internal_plan().plan_id,
        plan_sha256: SFX_STAGE_A_PLAN_SHA256,
        runtime_profile_id: "sa3-small-sfx-posttrained-standard-8step",
        runtime_profile_sha256: "04e5e1a89c40d304ec65b37548d81e38c57a1cccf624c92f71073325dae354f2",
        steps: 8,
        cfg_milli: 1_000,
        expected_trial_count: 48,
        allow_seed_extension: false,
        real_run_authorized: true,
        qualification_granted: false,
        cases,
    };
    let bytes = serde_json::to_vec_pretty(&run_plan)?;
    fs::write(output, bytes)?;
    Ok(())
}
