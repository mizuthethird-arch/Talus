mod mock_s3;

use mock_s3::MockS3Store;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use talus_ops::policy::SaveReason;
use talus_ops::s3::{SnapshotRecord, latest_record, parse_records, upload_snapshot};
use talus_ops::snapshot::save_snapshot;
use talus_ops::verify::verify_snapshots;

struct Bucket {
    root: PathBuf,
    store: MockS3Store,
}

impl Bucket {
    fn new(label: &str) -> Self {
        let root = std::env::temp_dir().join(format!("talus_ops_v_{label}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("world")).unwrap();
        let store = MockS3Store {
            root: root.join("s3"),
        };
        for level in ["one", "two"] {
            fs::write(root.join("world/level.dat"), level).unwrap();
            let saved =
                save_snapshot(&root.join("world"), &root.join("warm"), SaveReason::Manual).unwrap();
            upload_snapshot(&store, &root.join("warm"), &saved).unwrap();
        }
        Self { root, store }
    }

    fn rows(&self) -> String {
        fs::read_to_string(self.root.join("warm/snapshots.jsonl")).unwrap()
    }

    /** The newest snapshot is the one retention keeps, because both share a day. */
    fn kept(&self) -> SnapshotRecord {
        latest_record(&self.rows()).unwrap()
    }

    fn object(&self, record: &SnapshotRecord) -> PathBuf {
        self.store.root.join(&record.s3_key).join("files/level.dat")
    }

    fn command(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_talus-ops"))
            .arg("verify")
            .arg(&self.store.root)
            .arg(self.root.join("warm/snapshots.jsonl"))
            .arg(self.root.join("scratch"))
            .output()
            .unwrap()
    }
}

impl Drop for Bucket {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn intact_snapshots_pass_and_leave_no_scratch_files() {
    let bucket = Bucket::new("ok");
    let output = bucket.command();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "verified 1 snapshots\n"
    );
    assert!(!bucket.root.join("scratch").exists());
}

#[test]
fn a_changed_object_raises_an_alert_naming_the_snapshot() {
    let bucket = Bucket::new("changed");
    let kept = bucket.kept();
    fs::write(bucket.object(&kept), "TWO").unwrap();

    let output = bucket.command();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        format!(
            "ALERT snapshot {}: downloaded file does not match the manifest: level.dat\n",
            kept.id
        )
    );
    assert!(!bucket.root.join("scratch").exists());
}

#[test]
fn one_bad_snapshot_does_not_stop_the_others_being_checked() {
    let bucket = Bucket::new("all");
    let mut records = parse_records(&bucket.rows()).unwrap();
    // Different days, so retention keeps both.
    records[0].created_at = "86400".into();
    for record in &records {
        fs::remove_file(bucket.object(record)).unwrap();
    }

    let report = verify_snapshots(&bucket.store, &records, &bucket.root.join("scratch")).unwrap();

    assert_eq!((report.checked, report.failures.len()), (2, 2));
}

#[test]
fn snapshots_that_retention_expires_are_not_checked() {
    let bucket = Bucket::new("expired");
    let records = parse_records(&bucket.rows()).unwrap();
    fs::remove_file(bucket.object(&records[0])).unwrap();
    assert!(bucket.command().status.success());
}

#[test]
fn missing_damaged_or_empty_records_raise_an_alert() {
    let bucket = Bucket::new("records");
    let path = bucket.root.join("warm/snapshots.jsonl");
    for text in [Some(""), Some("not json\n"), None] {
        match text {
            Some(text) => fs::write(&path, text).unwrap(),
            None => fs::remove_file(&path).unwrap(),
        }
        let output = bucket.command();
        assert_eq!(output.status.code(), Some(1), "{text:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).starts_with("ALERT verification failed: "),
            "{output:?}"
        );
    }
}

#[test]
fn an_existing_scratch_folder_is_never_touched() {
    let bucket = Bucket::new("scratch");
    fs::create_dir(bucket.root.join("scratch")).unwrap();
    fs::write(bucket.root.join("scratch/mine"), "keep").unwrap();
    assert_eq!(bucket.command().status.code(), Some(1));
    assert!(bucket.root.join("scratch/mine").exists());
}

#[test]
fn the_weekly_schedule_runs_the_verify_command_once_a_week() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../infra/storage/verify.crontab");
    let text = fs::read_to_string(path).unwrap();
    let jobs: Vec<_> = text.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(jobs.len(), 1);
    let fields: Vec<_> = jobs[0].split_whitespace().collect();
    assert_eq!(fields[..5], ["0", "4", "*", "*", "1"]);
    assert_eq!(fields[5..7], ["talus-ops", "verify"]);
}
