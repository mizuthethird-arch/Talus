use std::fs::{self, File};
use std::path::PathBuf;
use std::process::Command;
use talus_ops::policy::SaveReason;
use talus_ops::snapshot::save_snapshot;

fn fixture(label: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("talus_ops_{label}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let world = root.join("world");
    fs::create_dir_all(world.join("region")).unwrap();
    fs::write(world.join("region/r.0.0.mca"), "chunks").unwrap();
    let snapshots = root.join("snapshots");
    (root, world, snapshots)
}

#[test]
fn copies_nested_files_and_logs_one_row() {
    let (root, world, snapshots) = fixture("copy");
    let record = save_snapshot(&world, &snapshots, SaveReason::FirstJoin).unwrap();
    let saved = snapshots.join(&record.snapshot_id).join("region/r.0.0.mca");
    assert_eq!(fs::read_to_string(saved).unwrap(), "chunks");
    let log = fs::read_to_string(snapshots.join("save_log.jsonl")).unwrap();
    assert_eq!(
        log,
        format!(
            "{{\"id\":\"{}\",\"snapshot_id\":\"{}\",\"reason\":\"first-join\",\"duration_ms\":{},\"created_at\":\"{}\"}}\n",
            record.id, record.snapshot_id, record.duration_ms, record.created_at
        )
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_a_missing_world_or_a_file_as_the_world() {
    let (root, world, snapshots) = fixture("missing");
    assert!(save_snapshot(&root.join("nope"), &snapshots, SaveReason::Manual).is_err());
    let file = world.join("region/r.0.0.mca");
    assert!(save_snapshot(&file, &snapshots, SaveReason::Manual).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_snapshots_inside_the_world() {
    let (root, world, _) = fixture("inside");
    for target in [world.clone(), world.join("backups")] {
        assert!(save_snapshot(&world, &target, SaveReason::Manual).is_err());
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn refuses_to_run_beside_another_save() {
    let (root, world, snapshots) = fixture("locked");
    fs::create_dir_all(&snapshots).unwrap();
    let lock = File::create(snapshots.join(".lock")).unwrap();
    lock.lock().unwrap();
    let error = save_snapshot(&world, &snapshots, SaveReason::Manual).unwrap_err();
    assert_eq!(error.to_string(), "another save is running");
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn refuses_links_and_removes_the_partial_copy() {
    let (root, world, snapshots) = fixture("link");
    std::os::unix::fs::symlink("/etc/hostname", world.join("region/link")).unwrap();
    assert!(save_snapshot(&world, &snapshots, SaveReason::Manual).is_err());
    let leftovers: Vec<_> = fs::read_dir(&snapshots)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(leftovers, [".lock"]);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_command_line_rejects_bad_arguments_and_reports_failures() {
    for (arguments, code) in [
        (vec![], 2),
        (vec!["save", "a", "b"], 2),
        (vec!["save", "a", "b", "whenever"], 2),
        (vec!["restore", "a", "b", "manual"], 2),
        (vec!["save", "does-not-exist", "b", "manual"], 1),
    ] {
        let status = Command::new(env!("CARGO_BIN_EXE_talus-ops"))
            .args(&arguments)
            .output()
            .unwrap()
            .status;
        assert_eq!(status.code(), Some(code), "{arguments:?}");
    }
}
