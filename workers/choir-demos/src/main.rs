use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};
use timbre_application::{GenerationService, JobStatus, MusicGenerationParams};
use timbre_infrastructure::{
    generation_engine::{PythonGenerationEngineAdapter, PythonGenerationEngineConfig},
    project_document_store::ProjectDocumentStore,
};

const PER_PART_TIMEOUT: Duration = Duration::from_secs(25 * 60);
const DURATION_SECONDS: f64 = 30.0;
const ALL_PART_IDS: [&str; 6] = [
    "boys-choir",
    "girls-choir",
    "young-adult-male-choir",
    "young-adult-female-choir",
    "middle-aged-male-choir",
    "middle-aged-female-choir",
];

#[derive(Clone, Copy)]
struct ChoirPart {
    id: &'static str,
    label: &'static str,
    caption: &'static str,
    lyrics: &'static str,
    lyrics_summary: &'static str,
}

const PARTS: [ChoirPart; 6] = [
    ChoirPart {
        id: "boys-choir",
        label: "童男合唱",
        caption: "Children's boys choir, multiple young boy voices singing together as a blended unison ensemble, bright innocent tone, wordless Ah and Ooh vowels, natural group blend, spacious hall, gentle cinematic accompaniment.",
        lyrics: "[Intro] Ah [Build] Ooh ah [Peak] Ah ah ah [Outro] Ooh",
        lyrics_summary: "Ah / Ooh 无词元音段落；多人童男齐唱与群声混融。",
    },
    ChoirPart {
        id: "girls-choir",
        label: "童女合唱",
        caption: "Children's girls choir, multiple young girl voices singing together as a pure unison ensemble, sweet light bright tone, wordless Ah and Ooh vowels, smooth group blend, spacious hall, gentle cinematic accompaniment.",
        lyrics: "[Intro] Ah [Build] Ooh ah [Peak] Ah ah ah [Outro] Ooh",
        lyrics_summary: "Ah / Ooh 无词元音段落；多人童女齐唱与群声混融。",
    },
    ChoirPart {
        id: "young-adult-male-choir",
        label: "青年男声合唱",
        caption: "Young adult male choir, several young men's voices singing together as a unified ensemble, warm focused tenor-baritone blend, wordless Ah and Ooh vowels, resonant group sound, spacious hall, restrained cinematic accompaniment.",
        lyrics: "[Intro] Ah [Build] Ooh ah [Peak] Ah ah ah [Outro] Ooh",
        lyrics_summary: "Ah / Ooh 无词元音段落；多名青年男声齐唱与群声混融。",
    },
    ChoirPart {
        id: "young-adult-female-choir",
        label: "青年女声合唱",
        caption: "Young adult female choir, several young women's voices singing together as a unified ensemble, clear bright soprano-alto blend, wordless Ah and Ooh vowels, smooth layered group sound, spacious hall, restrained cinematic accompaniment.",
        lyrics: "[Intro] Ah [Build] Ooh ah [Peak] Ah ah ah [Outro] Ooh",
        lyrics_summary: "Ah / Ooh 无词元音段落；多名青年女声齐唱与群声混融。",
    },
    ChoirPart {
        id: "middle-aged-male-choir",
        label: "中年男声合唱",
        caption: "Mature middle-aged male choir, multiple seasoned weathered men's voices singing together as a grounded unison ensemble, warm low full-bodied blend, wordless Ah and Ooh vowels, resonant group sound, spacious hall, restrained cinematic accompaniment.",
        lyrics: "[Intro] Ah [Build] Ooh ah [Peak] Ah ah ah [Outro] Ooh",
        lyrics_summary: "Ah / Ooh 无词元音段落；多名中年男声齐唱与群声混融。",
    },
    ChoirPart {
        id: "middle-aged-female-choir",
        label: "中年女声合唱",
        caption: "Mature middle-aged female choir, multiple seasoned women's voices singing together as a rounded unison ensemble, warm rich resonant blend, wordless Ah and Ooh vowels, full group sound, spacious hall, restrained cinematic accompaniment.",
        lyrics: "[Intro] Ah [Build] Ooh ah [Peak] Ah ah ah [Outro] Ooh",
        lyrics_summary: "Ah / Ooh 无词元音段落；多名中年女声齐唱与群声混融。",
    },
];

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("choir demo runner stopped: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), String> {
    let requested = requested_parts()?;
    let worker_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repository_root = worker_root
        .join("../..")
        .canonicalize()
        .map_err(|error| format!("resolve repository root: {error}"))?;
    let output_directory = worker_root.join("generated");
    let state_path = worker_root.join("state/project-document.json");
    fs::create_dir_all(&output_directory)
        .map_err(|error| format!("create generated directory: {error}"))?;

    let mut config = PythonGenerationEngineConfig::from_repository_root(&repository_root);
    config.music_timeout = PER_PART_TIMEOUT;
    let engine = Arc::new(PythonGenerationEngineAdapter::new(config));
    let store = Arc::new(ProjectDocumentStore::new(state_path));
    let service = GenerationService::new(engine, output_directory, store)
        .map_err(|error| format!("initialize generation use-case: {error}"))?;

    let manifest_path = worker_root.join("manifest.json");
    let mut entries = load_entries(&manifest_path)?;
    for part in requested {
        if completed_entry_exists(&entries, part.id, &worker_root) {
            println!(
                "{{\"partId\":\"{}\",\"status\":\"already_complete\"}}",
                part.id
            );
            continue;
        }

        let params = MusicGenerationParams {
            prompt: part.caption.to_owned(),
            lyrics: part.lyrics.to_owned(),
            instrumental: false,
            duration_seconds: DURATION_SECONDS,
            seed: 20_260_807,
            steps: 30,
            guidance: 7.5,
            bpm: Some(72),
            key: "E minor".to_owned(),
            structure: "4".to_owned(),
            lm_thinking: true,
        };
        let job_id = service.generate_music(params.clone()).map_err(|error| {
            format!(
                "{} queue failed [{}]: {error}",
                part.id,
                error.stable_code()
            )
        })?;
        println!(
            "{{\"partId\":\"{}\",\"jobId\":\"{}\",\"status\":\"queued\"}}",
            part.id, job_id
        );
        let started = Instant::now();
        let mut last_stage = String::new();
        let terminal = loop {
            thread::sleep(Duration::from_secs(1));
            let state = service
                .get_job(&job_id)
                .map_err(|error| format!("{} poll failed: {error}", part.id))?;
            if state.stage != last_stage {
                println!(
                    "{{\"partId\":\"{}\",\"jobId\":\"{}\",\"status\":\"{:?}\",\"stage\":\"{}\",\"progress\":{:.3}}}",
                    part.id,
                    job_id,
                    state.status,
                    state.stage.replace('"', "'"),
                    state.progress
                );
                last_stage.clone_from(&state.stage);
            }
            if state.status.is_terminal() {
                break state;
            }
            if started.elapsed() >= PER_PART_TIMEOUT {
                let _ = service.cancel_job(&job_id);
                write_manifest(
                    &manifest_path,
                    &entries,
                    "stopped",
                    Some(format!(
                        "{} exceeded the twelve-minute per-part limit",
                        part.id
                    )),
                )?;
                return Err(format!(
                    "{} exceeded twelve minutes; cancellation requested",
                    part.id
                ));
            }
        };

        if terminal.status != JobStatus::Succeeded {
            let detail = terminal.error.map_or_else(
                || format!("terminal status {:?}", terminal.status),
                |error| format!("{}: {}", error.code, error.message),
            );
            write_manifest(
                &manifest_path,
                &entries,
                "stopped",
                Some(format!("{} failed: {detail}", part.id)),
            )?;
            return Err(format!("{} failed; {detail}; no retry attempted", part.id));
        }
        let result = terminal
            .result
            .ok_or_else(|| format!("{} succeeded without a result", part.id))?;
        let duration = result.frames as f64 / f64::from(result.sample_rate_hz);
        if result.sample_rate_hz != 48_000
            || result.channels != 2
            || result.sample_width_bits != 24
            || !(29.5..=60.5).contains(&duration)
        {
            write_manifest(
                &manifest_path,
                &entries,
                "stopped",
                Some(format!("{} returned an invalid WAV contract", part.id)),
            )?;
            return Err(format!("{} returned an invalid WAV contract", part.id));
        }
        if result.gpu_name.trim().is_empty() || result.gpu_peak_allocated_bytes == 0 {
            write_manifest(
                &manifest_path,
                &entries,
                "stopped",
                Some(format!("{} lacked GPU execution evidence", part.id)),
            )?;
            return Err(format!(
                "{} lacked GPU evidence; possible CPU fallback",
                part.id
            ));
        }
        let wav_path = result
            .wav_path
            .strip_prefix(&worker_root)
            .map_err(|_| format!("{} output escaped choir demo root", part.id))?
            .to_string_lossy()
            .replace('\\', "/");
        entries.insert(
            part.id.to_owned(),
            json!({
                "profile_id": part.id,
                "voice_part": part.label,
                "demo": wav_path,
                "caption": part.caption,
                "lyrics": part.lyrics,
                "lyrics_summary": part.lyrics_summary,
                "request": {
                    "instrumental": params.instrumental,
                    "duration_seconds": params.duration_seconds,
                    "seed": params.seed,
                    "steps": params.steps,
                    "guidance": params.guidance,
                    "bpm": params.bpm,
                    "key": params.key,
                    "structure": params.structure,
                    "lm_thinking": params.lm_thinking
                },
                "result": {
                    "job_id": job_id.as_str(),
                    "sample_rate_hz": result.sample_rate_hz,
                    "channels": result.channels,
                    "sample_width_bits": result.sample_width_bits,
                    "duration_seconds": duration,
                    "bytes": result.bytes,
                    "sha256": result.sha256,
                    "engine": result.engine,
                    "elapsed_seconds": result.elapsed_seconds,
                    "generation_seconds": result.generation_seconds,
                    "gpu_name": result.gpu_name,
                    "gpu_peak_allocated_bytes": result.gpu_peak_allocated_bytes,
                    "gpu_peak_reserved_bytes": result.gpu_peak_reserved_bytes,
                    "runtime_revision": result.runtime_revision,
                    "model_revision": result.model_revision
                }
            }),
        );
        let status = if entries.len() == PARTS.len() {
            "complete"
        } else {
            "partial"
        };
        write_manifest(&manifest_path, &entries, status, None)?;
        println!(
            "{{\"partId\":\"{}\",\"status\":\"succeeded\",\"durationSeconds\":{duration:.3},\"gpu\":\"{}\"}}",
            part.id,
            result.gpu_name.replace('"', "'")
        );
    }
    let status = if entries.len() == PARTS.len() {
        "complete"
    } else {
        "partial"
    };
    write_manifest(&manifest_path, &entries, status, None)?;
    Ok(())
}

fn requested_parts() -> Result<Vec<ChoirPart>, String> {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    let ids = if arguments.is_empty() {
        ALL_PART_IDS.iter().map(ToString::to_string).collect()
    } else {
        arguments
    };
    let mut seen = BTreeSet::new();
    let mut parts = Vec::new();
    for id in ids {
        if !seen.insert(id.clone()) {
            return Err(format!("duplicate part id: {id}"));
        }
        let part = PARTS
            .iter()
            .find(|part| part.id == id)
            .copied()
            .ok_or_else(|| format!("unknown part id: {id}"))?;
        parts.push(part);
    }
    Ok(parts)
}

fn load_entries(path: &Path) -> Result<BTreeMap<String, Value>, String> {
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let manifest: Value = serde_json::from_slice(
        &fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?,
    )
    .map_err(|error| format!("parse {}: {error}", path.display()))?;
    let mut entries = BTreeMap::new();
    for entry in manifest["entries"].as_array().cloned().unwrap_or_default() {
        let id = entry["profile_id"]
            .as_str()
            .ok_or_else(|| "manifest entry lacks profile_id".to_owned())?;
        entries.insert(id.to_owned(), entry);
    }
    Ok(entries)
}

fn completed_entry_exists(entries: &BTreeMap<String, Value>, id: &str, root: &Path) -> bool {
    entries
        .get(id)
        .and_then(|entry| entry["demo"].as_str())
        .is_some_and(|relative| root.join(relative).is_file())
}

fn write_manifest(
    path: &Path,
    entries: &BTreeMap<String, Value>,
    status: &str,
    stop_reason: Option<String>,
) -> Result<(), String> {
    let completed = entries.keys().cloned().collect::<BTreeSet<_>>();
    let pending = ALL_PART_IDS
        .iter()
        .filter(|id| !completed.contains::<str>(*id))
        .copied()
        .collect::<Vec<_>>();
    let generated_unix_seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let manifest = json!({
        "schema_version": 1,
        "status": status,
        "generated_unix_seconds": generated_unix_seconds,
        "execution_contract": {
            "generation_use_case": "timbre_application::GenerationService::generate_music",
            "engine_adapter": "timbre_infrastructure::PythonGenerationEngineAdapter",
            "request_dto": "MusicGenerationParams (deny_unknown_fields)",
            "all_requests_are_vocal": true,
            "all_requests_are_multi_voice_choirs": true,
            "all_requests_enable_lm_thinking": true,
            "all_requests_use_thirty_steps": true,
            "per_part_timeout_seconds": PER_PART_TIMEOUT.as_secs(),
            "gpu_execution_required": true
        },
        "model_limitations": [
            "ACE-Step 年龄控制是软的，且有偏年轻倾向；童声与中年特征可能只部分像。",
            "单声部纯净度不保证，实际年龄感、性别感和群声分离效果必须由用户耳判。"
        ],
        "requested_part_count": PARTS.len(),
        "completed_part_count": entries.len(),
        "pending_part_ids": pending,
        "stop_reason": stop_reason,
        "entries": entries.values().cloned().collect::<Vec<_>>()
    });
    fs::write(
        path,
        serde_json::to_vec_pretty(&manifest)
            .map_err(|error| format!("serialize manifest: {error}"))?,
    )
    .map_err(|error| format!("write {}: {error}", path.display()))?;
    Ok(())
}
