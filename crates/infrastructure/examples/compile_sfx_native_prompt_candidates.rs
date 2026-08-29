use std::{env, fs, path::PathBuf};

use serde::Serialize;
use timbre_application::{
    SFX_NATIVE_DURATION_POLICY_VERSION, SFX_NATIVE_PROMPT_COMPILER_VERSION,
    SFX_NATIVE_PROMPT_SCHEMA_VERSION, SfxCategory, SfxNativePromptCandidateV1,
    SfxQualificationPreparationService, canonical_sha256,
};
use timbre_infrastructure::sfx_provider_adapter::compile_sfx_native_caption_candidates;

#[derive(Serialize)]
struct NativePromptManifestV1 {
    schema_version: &'static str,
    compiler_version: &'static str,
    duration_policy_version: &'static str,
    suite_sha256: &'static str,
    scenarios: Vec<NativePromptScenarioV1>,
    qualification_granted: bool,
}

#[derive(Serialize)]
struct NativePromptScenarioV1 {
    scenario_id: String,
    category: SfxCategory,
    intent_sha256: String,
    candidates: Vec<SfxNativePromptCandidateV1>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let service = SfxQualificationPreparationService::from_embedded_suite()?;
    let scenarios = service
        .suite()
        .categories
        .iter()
        .flat_map(|group| {
            group.scenarios.iter().map(|scenario| {
                Ok(NativePromptScenarioV1 {
                    scenario_id: scenario.scenario_id.clone(),
                    category: group.category,
                    intent_sha256: canonical_sha256(&scenario.intent)?,
                    candidates: compile_sfx_native_caption_candidates(&scenario.intent).map_err(
                        |error| std::io::Error::other(format!("{}: {}", error.code, error.message)),
                    )?,
                })
            })
        })
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    let manifest = NativePromptManifestV1 {
        schema_version: SFX_NATIVE_PROMPT_SCHEMA_VERSION,
        compiler_version: SFX_NATIVE_PROMPT_COMPILER_VERSION,
        duration_policy_version: SFX_NATIVE_DURATION_POLICY_VERSION,
        suite_sha256: timbre_application::SFX_STAGE_A_SUITE_SHA256,
        scenarios,
        qualification_granted: false,
    };
    let encoded = serde_json::to_string_pretty(&manifest)?;
    if let Some(path) = output_path()? {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, format!("{encoded}\n"))?;
    } else {
        println!("{encoded}");
    }
    Ok(())
}

fn output_path() -> Result<Option<PathBuf>, Box<dyn std::error::Error>> {
    let mut arguments = env::args().skip(1);
    match arguments.next() {
        None => Ok(None),
        Some(flag) if flag == "--output" => {
            let value = arguments.next().ok_or("--output requires a path")?;
            if arguments.next().is_some() {
                return Err("unexpected extra arguments".into());
            }
            Ok(Some(PathBuf::from(value)))
        }
        Some(_) => Err("usage: compile_sfx_native_prompt_candidates [--output PATH]".into()),
    }
}
