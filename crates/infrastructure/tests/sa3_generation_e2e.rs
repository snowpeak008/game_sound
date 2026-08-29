use std::{
    fs,
    path::PathBuf,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use timbre_application::{GenerationService, JobStatus, SfxGenerationParams};
use timbre_infrastructure::generation_engine::{
    PythonGenerationEngineAdapter, PythonGenerationEngineConfig,
};
use timbre_infrastructure::model_pack::ModelPackTrustCatalog;
use timbre_infrastructure::model_runtime::ModelRuntimeInspector;
use timbre_infrastructure::project_document_store::ProjectDocumentStore;
use timbre_infrastructure::runtime::RuntimePaths;

#[test]
#[ignore = "requires an idle NVIDIA GPU and the read-only local Stable Audio 3 runtime"]
fn generate_sfx_can_be_polled_to_a_real_wav() -> Result<(), Box<dyn std::error::Error>> {
    let repository_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let evidence_directory = repository_root.join(".project-evidence/tests/PX-100-c3");
    let runtime_paths = RuntimePaths::resolve(&repository_root)?;
    let model_runtime = Arc::new(ModelRuntimeInspector::new(
        runtime_paths.clone(),
        ModelPackTrustCatalog::default(),
    ));
    let engine = Arc::new(PythonGenerationEngineAdapter::new(
        PythonGenerationEngineConfig::from_runtime_directory(runtime_paths.runtime_directory()),
        model_runtime.clone(),
    ));
    let store = Arc::new(ProjectDocumentStore::new(
        repository_root
            .join("target")
            .join("sa3-generation-e2e")
            .join("project-document.json"),
    ));
    let service = GenerationService::new(engine, &evidence_directory, store, model_runtime)?;
    let job_id = service.generate_sfx(SfxGenerationParams {
        prompt: "A single short metallic game UI confirmation chime, clean transient and brief ringing decay".to_owned(),
        negative: "music, speech, voices, ambience".to_owned(),
        duration_seconds: 2.7,
        seed: 2_026_080_2,
        steps: 8,
        cfg: 1.0,
        mastering_profile: timbre_application::SfxMasteringProfile::UiTonalSoft,
    })?;
    let deadline = Instant::now() + Duration::from_secs(300);

    let completed = loop {
        let state = service.get_job(&job_id)?;
        if state.status.is_terminal() {
            break state;
        }
        if Instant::now() >= deadline {
            service.cancel_job(&job_id)?;
            return Err("Stable Audio 3 end-to-end job timed out".into());
        }
        thread::sleep(Duration::from_millis(100));
    };

    if completed.status != JobStatus::Succeeded {
        return Err(format!(
            "Stable Audio 3 job ended as {:?}: {:?}",
            completed.status, completed.error
        )
        .into());
    }
    let result = completed
        .result
        .as_ref()
        .ok_or("successful job has no result")?;
    if !result.wav_path.is_file() {
        return Err(format!("generated WAV is missing: {}", result.wav_path.display()).into());
    }
    if result.sample_rate_hz != 48_000 || result.channels != 2 || result.sample_width_bits != 24 {
        return Err("generated WAV does not meet the 48 kHz stereo PCM24 contract".into());
    }
    fs::write(
        evidence_directory.join("sa3-e2e-result.json"),
        serde_json::to_vec_pretty(&completed)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&completed)?);
    Ok(())
}
