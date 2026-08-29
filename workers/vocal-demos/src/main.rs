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

const PER_PROFILE_TIMEOUT: Duration = Duration::from_secs(12 * 60);
const DURATION_SECONDS: f64 = 30.0;
const ALL_PROFILE_IDS: [&str; 8] = [
    "female-warm-mid",
    "female-breathy",
    "female-clear-high",
    "male-warm-low",
    "male-clear-high",
    "androgynous-airy",
    "power-belt",
    "rhythmic-chant",
];

#[derive(Clone, Copy)]
struct Profile {
    id: &'static str,
    label: &'static str,
    caption_fragment: &'static str,
    lyrics: &'static str,
    lyrics_summary: &'static str,
}

const PROFILES: [Profile; 8] = [
    Profile {
        id: "female-warm-mid",
        label: "温暖女中音",
        caption_fragment: "warm intimate female mid-register lead vocal, natural phrasing, clear diction, affectionate rounded tone",
        lyrics: "[Intro] Mmm [Verse] Ah ah [Chorus] Oh ah oh [Outro] Mmm",
        lyrics_summary: "Mmm / Ah / Oh 的无词流行段落，突出温暖女中音。",
    },
    Profile {
        id: "female-breathy",
        label: "克制气声女声",
        caption_fragment: "restrained breathy female lead vocal, intimate close delivery, fragile phrasing, clear intelligible tone",
        lyrics: "[Intro] Mmm [Verse] Ooh [Chorus] Ah oh ah [Outro] Ooh",
        lyrics_summary: "Mmm / Ooh / Ah 的稀疏无词段落，突出近讲气声。",
    },
    Profile {
        id: "female-clear-high",
        label: "清亮女高音",
        caption_fragment: "clear high female lead vocal, bright focused upper register, agile phrasing, controlled vibrato",
        lyrics: "[Intro] [Verse] La la [Chorus] Ah la ah [Final Chorus] Ah ah la [Outro] Ooh",
        lyrics_summary: "La / Ah 的上行无词副歌，突出清亮高音与受控颤音。",
    },
    Profile {
        id: "male-warm-low",
        label: "温暖男低音",
        caption_fragment: "warm low male lead vocal, grounded baritone character, resonant chest tone, clear unforced diction",
        lyrics: "[Intro] Mmm [Verse] Oh oh [Chorus] Ah oh ah [Outro] Mmm",
        lyrics_summary: "Mmm / Oh / Ah 的低区无词段落，突出胸声与温暖男低音。",
    },
    Profile {
        id: "male-clear-high",
        label: "清亮男高音",
        caption_fragment: "clear high male lead vocal, agile tenor character, focused upper register, direct natural phrasing",
        lyrics: "[Intro] [Verse] Oh [Chorus] Oh ah oh [Final Chorus] Ah oh ah [Outro] Oh",
        lyrics_summary: "Oh / Ah 的高区无词副歌，突出聚焦男高音。",
    },
    Profile {
        id: "androgynous-airy",
        label: "中性空灵声线",
        caption_fragment: "airy androgynous mid-register lead vocal, neutral tone, soft clean attack, spacious restrained delivery",
        lyrics: "[Intro] Ooh [Drift] Mmm [Expansion] Ah ooh [Outro] Ooh",
        lyrics_summary: "Ooh / Mmm / Ah 的漂浮无词段落，突出中性与空灵质感。",
    },
    Profile {
        id: "power-belt",
        label: "力量爆发唱法",
        caption_fragment: "powerful clear mid-register lead vocal, controlled belting reserved for the chorus, firm onset, intelligible emotional peak",
        lyrics: "[Intro] [Verse] Oh [Build] Oh oh [Chorus] Ah oh ah [Climax] Ah ah oh [Outro] Oh",
        lyrics_summary: "Oh / Ah 的 build 与 climax，爆发只放在副歌和高潮。",
    },
    Profile {
        id: "rhythmic-chant",
        label: "节奏齐唱",
        caption_fragment: "rhythmic group chant, precise unison attacks, compact repeated vowels, energetic call-and-response",
        lyrics: "[Intro] Hey [Build] Hey oh [Chorus] Hey hey oh [Break] Oh [Final Chorus] Hey oh hey",
        lyrics_summary: "Hey / Oh 的短句呼应，突出整齐起音和节奏齐唱。",
    },
];

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("vocal demo runner stopped: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), String> {
    let requested = requested_profiles()?;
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
    config.music_timeout = PER_PROFILE_TIMEOUT;
    let engine = Arc::new(PythonGenerationEngineAdapter::new(config));
    let store = Arc::new(ProjectDocumentStore::new(state_path));
    let service = GenerationService::new(engine, output_directory, store)
        .map_err(|error| format!("initialize generation use-case: {error}"))?;

    let manifest_path = worker_root.join("manifest.json");
    let mut entries = load_entries(&manifest_path)?;
    for profile in requested {
        if completed_entry_exists(&entries, profile.id, &worker_root) {
            println!(
                "{{\"profileId\":\"{}\",\"status\":\"already_complete\"}}",
                profile.id
            );
            continue;
        }
        let prompt = format!(
            "Ethereal cinematic ambient-pop vocal timbre demo, dreamlike and weightless, slowly evolving synth pads, soft piano fragments, restrained rhythm section, spacious clean production, {}.",
            profile.caption_fragment
        );
        let params = MusicGenerationParams {
            prompt: prompt.clone(),
            lyrics: profile.lyrics.to_owned(),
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
                profile.id,
                error.stable_code()
            )
        })?;
        println!(
            "{{\"profileId\":\"{}\",\"jobId\":\"{}\",\"status\":\"queued\"}}",
            profile.id, job_id
        );
        let started = Instant::now();
        let mut last_stage = String::new();
        let terminal = loop {
            thread::sleep(Duration::from_secs(1));
            let state = service
                .get_job(&job_id)
                .map_err(|error| format!("{} poll failed: {error}", profile.id))?;
            if state.stage != last_stage {
                println!(
                    "{{\"profileId\":\"{}\",\"jobId\":\"{}\",\"status\":\"{:?}\",\"stage\":\"{}\",\"progress\":{:.3}}}",
                    profile.id,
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
            if started.elapsed() >= PER_PROFILE_TIMEOUT {
                let _ = service.cancel_job(&job_id);
                write_manifest(
                    &manifest_path,
                    &worker_root,
                    &entries,
                    "stopped",
                    Some(format!(
                        "{} exceeded the twelve-minute per-profile limit",
                        profile.id
                    )),
                )?;
                return Err(format!(
                    "{} exceeded twelve minutes; cancellation requested",
                    profile.id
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
                &worker_root,
                &entries,
                "stopped",
                Some(format!("{} failed: {detail}", profile.id)),
            )?;
            return Err(format!(
                "{} failed; {detail}; no retry attempted",
                profile.id
            ));
        }
        let result = terminal
            .result
            .ok_or_else(|| format!("{} succeeded without a result", profile.id))?;
        let duration = result.frames as f64 / f64::from(result.sample_rate_hz);
        if result.sample_rate_hz != 48_000
            || result.channels != 2
            || result.sample_width_bits != 24
            || !(29.5..=60.5).contains(&duration)
        {
            write_manifest(
                &manifest_path,
                &worker_root,
                &entries,
                "stopped",
                Some(format!("{} returned an invalid WAV contract", profile.id)),
            )?;
            return Err(format!("{} returned an invalid WAV contract", profile.id));
        }
        if result.gpu_name.trim().is_empty() || result.gpu_peak_allocated_bytes == 0 {
            write_manifest(
                &manifest_path,
                &worker_root,
                &entries,
                "stopped",
                Some(format!("{} lacked GPU execution evidence", profile.id)),
            )?;
            return Err(format!(
                "{} lacked GPU evidence; possible CPU fallback",
                profile.id
            ));
        }
        let wav_path = result
            .wav_path
            .strip_prefix(&worker_root)
            .map_err(|_| format!("{} output escaped vocal demo root", profile.id))?
            .to_string_lossy()
            .replace('\\', "/");
        entries.insert(
            profile.id.to_owned(),
            json!({
                "profile_id": profile.id,
                "label": profile.label,
                "demo": wav_path,
                "caption": prompt,
                "caption_summary": profile.caption_fragment,
                "lyrics_summary": profile.lyrics_summary,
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
        let status = if entries.len() == PROFILES.len() {
            "complete"
        } else {
            "partial"
        };
        write_manifest(&manifest_path, &worker_root, &entries, status, None)?;
        println!(
            "{{\"profileId\":\"{}\",\"status\":\"succeeded\",\"durationSeconds\":{duration:.3},\"gpu\":\"{}\"}}",
            profile.id,
            result.gpu_name.replace('"', "'")
        );
    }
    let status = if entries.len() == PROFILES.len() {
        "complete"
    } else {
        "partial"
    };
    write_manifest(&manifest_path, &worker_root, &entries, status, None)?;
    Ok(())
}

fn requested_profiles() -> Result<Vec<Profile>, String> {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    let ids = if arguments.is_empty() {
        ALL_PROFILE_IDS.iter().map(ToString::to_string).collect()
    } else {
        arguments
    };
    let mut seen = BTreeSet::new();
    let mut profiles = Vec::new();
    for id in ids {
        if !seen.insert(id.clone()) {
            return Err(format!("duplicate profile id: {id}"));
        }
        let profile = PROFILES
            .iter()
            .find(|profile| profile.id == id)
            .copied()
            .ok_or_else(|| format!("unknown profile id: {id}"))?;
        profiles.push(profile);
    }
    Ok(profiles)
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
    _root: &Path,
    entries: &BTreeMap<String, Value>,
    status: &str,
    stop_reason: Option<String>,
) -> Result<(), String> {
    let completed = entries.keys().cloned().collect::<BTreeSet<_>>();
    let pending = ALL_PROFILE_IDS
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
            "all_requests_enable_lm_thinking": true,
            "per_profile_timeout_seconds": PER_PROFILE_TIMEOUT.as_secs(),
            "gpu_execution_required": true
        },
        "requested_profile_count": PROFILES.len(),
        "completed_profile_count": entries.len(),
        "pending_profile_ids": pending,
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
