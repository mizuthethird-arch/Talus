mod mock_s3;

use mock_s3::MockS3Store;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use talus_ops::policy::SaveReason;
use talus_ops::s3::{SnapshotRecord, latest_record, upload_snapshot};
use talus_ops::snapshot::save_snapshot;

fn row(id: &str) -> String {
    format!(
        "{{\"id\":\"{id}\",\"s3_key\":\"snapshots/{id}/\",\"checksum\":\"abc\",\"size\":5,\"created_at\":\"1\",\"kind\":\"manual\"}}\n"
    )
}

#[test]
fn picks_the_newest_record_by_numeric_id_whatever_the_line_order() {
    let text = format!("{}{}{}", row("9"), row("100"), row("20"));
    let expected = SnapshotRecord {
        id: "100".into(),
        s3_key: "snapshots/100/".into(),
        checksum: "abc".into(),
        size: 5,
        created_at: "1".into(),
        kind: "manual".into(),
    };
    assert_eq!(latest_record(&text).unwrap(), expected);
}

#[test]
fn rejects_empty_or_invalid_records() {
    for text in [
        String::new(),
        "not json\n".to_string(),
        format!("{}{{\"id\":\"2\"", row("1")),
        row("1").replace("\"size\":5", "\"size\":-1"),
        row("1").replace("\"kind\"", "\"extra\":1,\"kind\""),
        row("x"),
    ] {
        assert!(latest_record(&text).is_err(), "{text}");
    }
}

struct Drill {
    root: PathBuf,
}

impl Drill {
    fn new(label: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("talus_ops_cli_{label}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("world")).unwrap();
        fs::write(root.join("world/level.dat"), "level").unwrap();
        let saved =
            save_snapshot(&root.join("world"), &root.join("warm"), SaveReason::Manual).unwrap();
        let store = MockS3Store {
            root: root.join("s3"),
        };
        upload_snapshot(&store, &root.join("warm"), &saved).unwrap();
        Self { root }
    }

    fn restore(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_talus-ops"))
            .arg("restore")
            .arg(self.root.join("s3"))
            .arg(self.root.join("warm/snapshots.jsonl"))
            .arg(self.root.join("restored"))
            .output()
            .unwrap()
    }
}

impl Drop for Drill {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn the_restore_command_restores_the_latest_snapshot() {
    let drill = Drill::new("ok");
    let output = drill.restore();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read_to_string(drill.root.join("restored/level.dat")).unwrap(),
        "level"
    );
}

#[test]
fn the_restore_command_fails_without_records() {
    let drill = Drill::new("norecords");
    fs::remove_file(drill.root.join("warm/snapshots.jsonl")).unwrap();
    let output = drill.restore();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("restore failed: "));
    assert!(!drill.root.join("restored").exists());
}

#[test]
fn a_corrupted_snapshot_is_rejected_naming_the_file_and_leaving_nothing() {
    let drill = Drill::new("corrupt");
    let records = fs::read_to_string(drill.root.join("warm/snapshots.jsonl")).unwrap();
    let key = latest_record(&records).unwrap().s3_key;
    fs::write(
        drill.root.join("s3").join(key).join("files/level.dat"),
        "LEVEL",
    )
    .unwrap();

    let output = drill.restore();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "restore failed: downloaded file does not match the manifest: level.dat\n"
    );
    assert!(!drill.root.join("restored").exists());
    assert!(!drill.root.join("restored.partial").exists());
}
