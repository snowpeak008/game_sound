use std::{fs, path::PathBuf, time::Duration};

use timbre_infrastructure::engine_worker::{
    EngineWorkerCancelToken, EngineWorkerJob, EngineWorkerPort, EngineWorkerRequest,
    PythonEngineWorkerAdapter, PythonWorkerLaunch,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let python =
        PathBuf::from(arguments.next().ok_or(
            "usage: engine_worker_smoke <python> <worker.py> <job.json> [timeout-seconds]",
        )?);
    let worker_script = PathBuf::from(
        arguments
            .next()
            .ok_or("worker script argument is missing")?,
    );
    let job_path = PathBuf::from(arguments.next().ok_or("job JSON argument is missing")?);
    let timeout_seconds = arguments
        .next()
        .map_or_else(|| Ok(900_u64), |value| value.to_string_lossy().parse())?;
    if arguments.next().is_some() {
        return Err("unexpected trailing arguments".into());
    }

    let job: EngineWorkerJob = serde_json::from_slice(&fs::read(job_path)?)?;
    let request = EngineWorkerRequest {
        launch: PythonWorkerLaunch {
            python_executable: python,
            worker_script,
            working_directory: std::env::current_dir().ok(),
        },
        job,
        timeout: Duration::from_secs(timeout_seconds),
    };
    let adapter = PythonEngineWorkerAdapter;
    let result = adapter.run(
        request,
        &mut |event| {
            println!(
                "{}",
                serde_json::json!({
                    "type": "progress",
                    "job_id": event.job_id,
                    "progress": event.fraction,
                    "stage": event.stage,
                })
            );
        },
        &EngineWorkerCancelToken::default(),
    )?;
    println!("{}", serde_json::to_string(&result)?);
    Ok(())
}
