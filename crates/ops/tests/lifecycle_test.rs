mod mock_s3;

use mock_s3::MockS3Store;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use talus_ops::retention::{EXPIRED_TAG, RetentionStore, apply_retention};
use talus_ops::s3::SnapshotRecord;

/** 1970-01-01 plus this is a Monday, so ten daily snapshots span two weeks. */
const MONDAY: u64 = 1_767_571_200;

/** Applies `infra/storage/lifecycle.json` to the mock bucket, as S3 would after the rule's days. */
fn apply_lifecycle(bucket: &Path) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../infra/storage/lifecycle.json");
    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let rules = config["Rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["Status"], "Enabled");
    assert_eq!(rules[0]["Filter"]["Tag"]["Key"], EXPIRED_TAG.0);
    assert_eq!(rules[0]["Filter"]["Tag"]["Value"], EXPIRED_TAG.1);
    assert_eq!(rules[0]["Expiration"]["Days"], 1);
    assert_eq!(rules[0]["NoncurrentVersionExpiration"]["NoncurrentDays"], 1);
    let tagged = fs::read_to_string(bucket.join(".expired-tags")).unwrap_or_default();
    for prefix in tagged.lines() {
        let _ = fs::remove_dir_all(bucket.join(prefix));
    }
}

fn bucket(label: &str) -> (PathBuf, Vec<SnapshotRecord>) {
    let root = std::env::temp_dir().join(format!("talus_ops_lc_{label}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let records = (1..=10)
        .map(|n: u64| {
            fs::create_dir_all(root.join(format!("s3/snapshots/{n}/files"))).unwrap();
            SnapshotRecord {
                id: n.to_string(),
                s3_key: format!("snapshots/{n}/"),
                checksum: "abc".into(),
                size: 0,
                created_at: (MONDAY + (n - 1) * 86_400).to_string(),
                kind: "idle".into(),
            }
        })
        .collect();
    (root, records)
}

fn remaining(root: &Path) -> Vec<u64> {
    let mut ids: Vec<u64> = fs::read_dir(root.join("s3/snapshots"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_str().unwrap().parse().unwrap())
        .collect();
    ids.sort();
    ids
}

#[test]
fn the_lifecycle_rule_deletes_only_what_retention_tagged() {
    let (root, records) = bucket("apply");
    let store = MockS3Store {
        root: root.join("s3"),
    };

    let plan = apply_retention(&store, &records).unwrap();
    assert_eq!(remaining(&root).len(), 10, "tagging alone deletes nothing");
    apply_lifecycle(&store.root);

    // Daily keeps 4..=10; the first week's newest, 7, is already one of them.
    assert_eq!(remaining(&root), [4, 5, 6, 7, 8, 9, 10]);
    assert_eq!(plan.expire.len(), 3);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_failing_store_stops_retention_with_an_error() {
    struct Failing;
    impl RetentionStore for Failing {
        fn tag(&self, _prefix: &str, _key: &str, _value: &str) -> io::Result<()> {
            Err(io::Error::other("store unreachable"))
        }
    }
    let (root, records) = bucket("failing");
    assert!(apply_retention(&Failing, &records).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_retain_command_tags_expired_snapshots_and_refuses_bad_records() {
    let (root, records) = bucket("cli");
    let rows: String = records
        .iter()
        .map(|r| {
            format!(
                "{{\"id\":\"{}\",\"s3_key\":\"{}\",\"checksum\":\"abc\",\"size\":0,\"created_at\":\"{}\",\"kind\":\"idle\"}}\n",
                r.id, r.s3_key, r.created_at
            )
        })
        .collect();
    let retain = |text: &str| {
        fs::write(root.join("snapshots.jsonl"), text).unwrap();
        Command::new(env!("CARGO_BIN_EXE_talus-ops"))
            .arg("retain")
            .arg(root.join("s3"))
            .arg(root.join("snapshots.jsonl"))
            .output()
            .unwrap()
    };

    let refused = retain(&format!("{rows}not json\n"));
    assert_eq!(refused.status.code(), Some(1));
    assert!(!root.join("s3/.expired-tags").exists());

    let output = retain(&rows);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "retention kept 7, expired 3\n"
    );
    apply_lifecycle(&root.join("s3"));
    assert_eq!(remaining(&root), [4, 5, 6, 7, 8, 9, 10]);
    fs::remove_dir_all(root).unwrap();
}
