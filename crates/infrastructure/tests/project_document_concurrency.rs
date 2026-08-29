use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::json;
use timbre_application::{
    ProjectDocumentStoreCasOutcome, ProjectDocumentStorePort, ValidatedProjectDocument,
};
use timbre_domain::{ExtensionValue, ProjectDocument, ProjectRevision};
use timbre_infrastructure::project_document_store::ProjectDocumentStore;

static TEST_SEQUENCE: AtomicU64 = AtomicU64::new(1);
const CHILD_MODE: &str = "TIMBRE_PROJECT_DOCUMENT_CHILD_MODE";

#[derive(Debug, Serialize, Deserialize)]
struct ChildCasResult {
    outcome: String,
    current: Option<ProjectDocument>,
    error: Option<String>,
}

#[test]
fn project_document_two_processes_produce_exactly_one_applied_and_one_conflict_for_100_rounds() {
    let directory = exclusive_test_directory("process-cas");
    let document_path = directory.join("project-document.json");
    let coordinator = ProjectDocumentStore::new(&document_path);
    coordinator.load().expect("initialize process CAS document");

    let mut applied_count = 0_u64;
    let mut conflict_count = 0_u64;
    for round in 0..100_u64 {
        let original = coordinator.load().expect("load round base");
        let keys = [
            format!("test.processleft{round}"),
            format!("test.processright{round}"),
        ];
        let proposals = keys
            .each_ref()
            .map(|key| proposal_with_extension(&original, key, json!({"round": round})));
        let gate = directory.join(format!("round-{round}.gate"));
        let ready_paths = [
            directory.join(format!("round-{round}-left.ready")),
            directory.join(format!("round-{round}-right.ready")),
        ];
        let proposal_paths = [
            directory.join(format!("round-{round}-left.proposal.json")),
            directory.join(format!("round-{round}-right.proposal.json")),
        ];
        let result_paths = [
            directory.join(format!("round-{round}-left.result.json")),
            directory.join(format!("round-{round}-right.result.json")),
        ];
        for (path, proposal) in proposal_paths.iter().zip(proposals.iter()) {
            exclusive_write(
                path,
                &serde_json::to_vec(proposal.document()).expect("proposal JSON"),
            );
        }

        let mut children: Vec<_> = (0..2)
            .map(|index| {
                spawn_child(&[
                    (CHILD_MODE, "cas".to_owned()),
                    ("TIMBRE_DOCUMENT_PATH", path_text(&document_path)),
                    (
                        "TIMBRE_EXPECTED_REVISION",
                        original.revision().get().to_string(),
                    ),
                    ("TIMBRE_PROPOSAL_PATH", path_text(&proposal_paths[index])),
                    ("TIMBRE_RESULT_PATH", path_text(&result_paths[index])),
                    ("TIMBRE_READY_PATH", path_text(&ready_paths[index])),
                    ("TIMBRE_GATE_PATH", path_text(&gate)),
                ])
            })
            .collect();
        for ready in &ready_paths {
            wait_for_path(ready, Duration::from_secs(10));
        }
        exclusive_write(&gate, b"go");
        for child in &mut children {
            let status = child.wait().expect("wait for CAS child");
            assert!(status.success(), "CAS child failed with {status}");
        }

        let results: Vec<ChildCasResult> = result_paths
            .iter()
            .map(|path| {
                serde_json::from_slice(&fs::read(path).expect("child CAS result bytes"))
                    .expect("child CAS result JSON")
            })
            .collect();
        assert!(
            results.iter().all(|result| result.error.is_none()),
            "round {round} had a storage error: {results:?}"
        );
        assert_eq!(
            results
                .iter()
                .filter(|result| result.outcome == "applied")
                .count(),
            1,
            "round {round} must have exactly one applied result"
        );
        assert_eq!(
            results
                .iter()
                .filter(|result| result.outcome == "conflict")
                .count(),
            1,
            "round {round} must have exactly one conflict result"
        );
        applied_count += 1;
        conflict_count += 1;

        let current = results
            .into_iter()
            .find_map(|result| result.current)
            .expect("conflict carries current document");
        let current = ValidatedProjectDocument::new(current).expect("validated conflict current");
        let missing_key = keys
            .iter()
            .find(|key| !current.extensions().contains_key(key.as_str()))
            .expect("exactly one process extension is missing");
        let merged = proposal_with_extension(&current, missing_key, json!({"round": round}));
        assert!(matches!(
            coordinator
                .compare_and_swap(current.revision(), &merged)
                .expect("merge process conflict"),
            ProjectDocumentStoreCasOutcome::Applied { .. }
        ));
        let loaded = coordinator.load().expect("load merged process result");
        assert_eq!(loaded.revision().get(), (round + 1) * 2);
        assert!(loaded.extensions().contains_key(&keys[0]));
        assert!(loaded.extensions().contains_key(&keys[1]));

        for path in std::iter::once(gate)
            .chain(ready_paths)
            .chain(proposal_paths)
            .chain(result_paths)
        {
            fs::remove_file(path).expect("remove owned round helper file");
        }
    }
    assert_eq!(applied_count, 100);
    assert_eq!(conflict_count, 100);
    drop(coordinator);
    fs::remove_dir_all(directory).expect("remove process CAS directory");
}

#[test]
fn project_document_process_exit_releases_lock_and_next_store_recovers_backup_and_temp() {
    let directory = exclusive_test_directory("crash-release");
    let document_path = directory.join("project-document.json");
    let store = ProjectDocumentStore::new(&document_path);
    let original = store.load().expect("initialize crash document");
    let ready = directory.join("crash.ready");
    let mut child = spawn_child(&[
        (CHILD_MODE, "crash_during_replace".to_owned()),
        ("TIMBRE_DOCUMENT_PATH", path_text(&document_path)),
        ("TIMBRE_READY_PATH", path_text(&ready)),
    ]);
    wait_for_path(&ready, Duration::from_secs(10));
    let status = child.wait().expect("wait for crashing lock holder");
    assert_eq!(
        status.code(),
        Some(86),
        "child exits without running destructors"
    );

    let recovered = store.load().expect("OS releases lock and store recovers");
    assert_eq!(recovered, original);
    assert!(document_path.is_file());
    assert!(!document_path.with_extension("json.backup").exists());
    assert!(
        !document_path
            .with_extension("json.tmp-crash-child")
            .exists()
    );
    assert!(document_path.with_extension("json.lock").is_file());
    drop(store);
    fs::remove_dir_all(directory).expect("remove crash recovery directory");
}

#[test]
fn project_document_load_cannot_observe_a_locked_backup_temp_intermediate_state() {
    let directory = exclusive_test_directory("intermediate-lock");
    let document_path = directory.join("project-document.json");
    let initializer = ProjectDocumentStore::new(&document_path);
    let expected = initializer
        .load()
        .expect("initialize intermediate document");
    let ready = directory.join("intermediate.ready");
    let gate = directory.join("intermediate.gate");
    let mut child = spawn_child(&[
        (CHILD_MODE, "hold_intermediate".to_owned()),
        ("TIMBRE_DOCUMENT_PATH", path_text(&document_path)),
        ("TIMBRE_READY_PATH", path_text(&ready)),
        ("TIMBRE_GATE_PATH", path_text(&gate)),
    ]);
    wait_for_path(&ready, Duration::from_secs(10));

    let second_store = ProjectDocumentStore::new(&document_path);
    let (sender, receiver) = std::sync::mpsc::channel();
    let reader = thread::spawn(move || sender.send(second_store.load()).expect("send load result"));
    assert!(
        receiver.recv_timeout(Duration::from_millis(150)).is_err(),
        "load must block on the process holding the transaction lock"
    );
    exclusive_write(&gate, b"release");
    let loaded = receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("load completes after release")
        .expect("load after intermediate state");
    reader.join().expect("reader thread");
    assert_eq!(loaded, expected);
    assert!(child.wait().expect("wait for holder child").success());
    assert!(!document_path.with_extension("json.backup").exists());
    assert!(!document_path.with_extension("json.tmp-hold-child").exists());
    drop(initializer);
    fs::remove_dir_all(directory).expect("remove intermediate directory");
}

/// Child-only test entry point. Normal test runs return immediately; parent tests invoke this
/// exact test in a fresh process with one explicit mode.
#[test]
fn project_document_process_child() {
    let Ok(mode) = std::env::var(CHILD_MODE) else {
        return;
    };
    match mode.as_str() {
        "cas" => run_cas_child(),
        "crash_during_replace" => run_lock_holder_child(true),
        "hold_intermediate" => run_lock_holder_child(false),
        _ => panic!("unknown child mode: {mode}"),
    }
}

fn run_cas_child() {
    let document_path = required_path("TIMBRE_DOCUMENT_PATH");
    let proposal_path = required_path("TIMBRE_PROPOSAL_PATH");
    let result_path = required_path("TIMBRE_RESULT_PATH");
    let ready_path = required_path("TIMBRE_READY_PATH");
    let gate_path = required_path("TIMBRE_GATE_PATH");
    let expected_revision = ProjectRevision::new(
        std::env::var("TIMBRE_EXPECTED_REVISION")
            .expect("expected revision env")
            .parse()
            .expect("expected revision integer"),
    )
    .expect("safe expected revision");
    let proposal: ProjectDocument =
        serde_json::from_slice(&fs::read(&proposal_path).expect("proposal document bytes"))
            .expect("proposal document JSON");
    let proposal = ValidatedProjectDocument::new(proposal).expect("validated child proposal");
    exclusive_write(&ready_path, b"ready");
    wait_for_path(&gate_path, Duration::from_secs(10));
    let store = ProjectDocumentStore::new(document_path);
    let result = match store.compare_and_swap(expected_revision, &proposal) {
        Ok(ProjectDocumentStoreCasOutcome::Applied { .. }) => ChildCasResult {
            outcome: "applied".to_owned(),
            current: None,
            error: None,
        },
        Ok(ProjectDocumentStoreCasOutcome::Conflict { current }) => ChildCasResult {
            outcome: "conflict".to_owned(),
            current: Some(current.into_document()),
            error: None,
        },
        Err(error) => ChildCasResult {
            outcome: "storage_error".to_owned(),
            current: None,
            error: Some(error.to_string()),
        },
    };
    exclusive_write(
        &result_path,
        &serde_json::to_vec(&result).expect("child result JSON"),
    );
}

fn run_lock_holder_child(crash: bool) {
    let document_path = required_path("TIMBRE_DOCUMENT_PATH");
    let ready_path = required_path("TIMBRE_READY_PATH");
    let lock_path = document_path.with_extension("json.lock");
    let mut lock_options = OpenOptions::new();
    lock_options.read(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;

        const FILE_SHARE_READ: u32 = 0x0000_0001;
        const FILE_SHARE_WRITE: u32 = 0x0000_0002;
        lock_options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
    }
    let lock = lock_options
        .open(&lock_path)
        .expect("open stable transaction lock with production sharing");
    lock.lock().expect("hold OS transaction lock");
    let backup_path = document_path.with_extension("json.backup");
    let temp_path = if crash {
        document_path.with_extension("json.tmp-crash-child")
    } else {
        document_path.with_extension("json.tmp-hold-child")
    };
    fs::rename(&document_path, &backup_path).expect("stage child backup");
    exclusive_write(&temp_path, b"incomplete");
    exclusive_write(&ready_path, b"locked");
    if crash {
        std::process::exit(86);
    }
    let gate_path = required_path("TIMBRE_GATE_PATH");
    wait_for_path(&gate_path, Duration::from_secs(10));
    fs::remove_file(&temp_path).expect("remove held temp");
    fs::rename(&backup_path, &document_path).expect("restore held backup");
    File::unlock(&lock).expect("release held OS lock");
}

fn proposal_with_extension(
    base: &ValidatedProjectDocument,
    key: &str,
    value: serde_json::Value,
) -> ValidatedProjectDocument {
    let mut proposal = base.document().clone();
    proposal
        .set_extension(
            key,
            serde_json::from_value::<ExtensionValue>(value).expect("extension value"),
            "2026-08-10T00:00:00Z",
        )
        .expect("set process proposal extension");
    ValidatedProjectDocument::new(proposal).expect("validated process proposal")
}

fn spawn_child(environment: &[(&str, String)]) -> Child {
    let mut command = Command::new(std::env::current_exe().expect("current test executable"));
    command
        .args([
            "--exact",
            "project_document_process_child",
            "--nocapture",
            "--test-threads=1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (name, value) in environment {
        command.env(name, value);
    }
    command.spawn().expect("spawn project document child")
}

fn required_path(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("missing {name}")))
}

fn wait_for_path(path: &Path, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while !path.exists() {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {}",
            path.display()
        );
        thread::sleep(Duration::from_millis(1));
    }
}

fn exclusive_write(path: &Path, bytes: &[u8]) {
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .unwrap_or_else(|error| panic!("exclusive-create {}: {error}", path.display()));
    file.write_all(bytes)
        .unwrap_or_else(|error| panic!("write {}: {error}", path.display()));
    file.sync_all()
        .unwrap_or_else(|error| panic!("sync {}: {error}", path.display()));
}

fn exclusive_test_directory(name: &str) -> PathBuf {
    loop {
        let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let candidate = std::env::temp_dir().join(format!(
            "timbre-project-concurrency-{name}-{}-{sequence}",
            std::process::id()
        ));
        match fs::create_dir(&candidate) {
            Ok(()) => return candidate,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => panic!("create exclusive test directory: {error}"),
        }
    }
}

fn path_text(path: &Path) -> String {
    path.to_str().expect("test path is Unicode").to_owned()
}
