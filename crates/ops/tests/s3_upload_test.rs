mod mock_s3;

use mock_s3::MockS3Store;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use talus_ops::manifest::hash_text;
use talus_ops::policy::SaveReason;
use talus_ops::s3::{ObjectStore, SnapshotRecord, upload_snapshot, verify_warm_copy};
use talus_ops::snapshot::{SaveRecord, save_snapshot};

fn fixture(label: &str) -> (PathBuf, SaveRecord, MockS3Store) {
    let root = std::env::temp_dir().join(format!("talus_ops_up_{label}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("world")).unwrap();
    fs::write(root.join("world/level.dat"), "level").unwrap();
    let saved = save_snapshot(&root.join("world"), &root.join("warm"), SaveReason::Idle).unwrap();
    let store = MockS3Store {
        root: root.join("s3"),
    };
    (root, saved, store)
}

#[test]
fn uploads_under_a_prefix_per_version_and_records_the_row() {
    let (root, saved, store) = fixture("prefix");
    let record = upload_snapshot(&store, &root.join("warm"), &saved).unwrap();

    assert_eq!(record.id, saved.snapshot_id);
    assert_eq!(record.s3_key, format!("snapshots/{}/", saved.snapshot_id));
    assert_eq!((record.size, record.kind.as_str()), (5, "idle"));
    assert_eq!(record.created_at, saved.created_at);
    let uploaded = store.root.join(&record.s3_key);
    let manifest = fs::read_to_string(uploaded.join("manifest")).unwrap();
    assert_eq!(record.checksum, hash_text(&manifest));
    assert!(uploaded.join("files/level.dat").is_file());
    assert_eq!(
        fs::read_to_string(root.join("warm/snapshots.jsonl")).unwrap(),
        format!(
            "{{\"id\":\"{}\",\"s3_key\":\"{}\",\"checksum\":\"{}\",\"size\":5,\"created_at\":\"{}\",\"kind\":\"idle\"}}\n",
            record.id, record.s3_key, record.checksum, record.created_at
        )
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn keeps_the_warm_copy_and_detects_when_it_stops_matching() {
    let (root, saved, store) = fixture("warm");
    let warm = root.join("warm");
    let record = upload_snapshot(&store, &warm, &saved).unwrap();
    assert!(verify_warm_copy(&warm, &record).is_ok());
    assert_eq!(
        fs::read_to_string(warm.join(format!("{}.manifest", record.id))).unwrap(),
        fs::read_to_string(store.root.join(&record.s3_key).join("manifest")).unwrap()
    );
    fs::write(warm.join(&record.id).join("level.dat"), "LEVEL").unwrap();
    assert!(verify_warm_copy(&warm, &record).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn never_overwrites_an_uploaded_version() {
    let (root, saved, store) = fixture("twice");
    let record = upload_snapshot(&store, &root.join("warm"), &saved).unwrap();
    fs::write(root.join("warm").join(&record.id).join("level.dat"), "new").unwrap();
    assert!(upload_snapshot(&store, &root.join("warm"), &saved).is_err());
    let uploaded = store.root.join(&record.s3_key).join("files/level.dat");
    assert_eq!(fs::read_to_string(uploaded).unwrap(), "level");
    fs::remove_dir_all(root).unwrap();
}

struct ChangingStore {
    inner: MockS3Store,
    warm_file: PathBuf,
}

impl ObjectStore for ChangingStore {
    fn put_new(&self, key: &str, source: &Path) -> io::Result<()> {
        self.inner.put_new(key, source)?;
        fs::write(&self.warm_file, "changed during upload")
    }

    fn get(&self, key: &str, destination: &Path) -> io::Result<()> {
        self.inner.get(key, destination)
    }
}

#[test]
fn publishes_no_manifest_when_the_warm_copy_changes_during_upload() {
    let (root, saved, inner) = fixture("changing");
    let s3 = inner.root.clone();
    let store = ChangingStore {
        inner,
        warm_file: root.join("warm").join(&saved.snapshot_id).join("level.dat"),
    };
    assert!(upload_snapshot(&store, &root.join("warm"), &saved).is_err());
    let prefix = s3.join(format!("snapshots/{}", saved.snapshot_id));
    assert!(!prefix.join("manifest").exists());
    assert!(!root.join("warm/snapshots.jsonl").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_a_snapshot_id_that_could_leave_the_folder() {
    let (root, mut saved, store) = fixture("hostile");
    let record = SnapshotRecord {
        id: "../world".to_string(),
        s3_key: String::new(),
        checksum: String::new(),
        size: 0,
        created_at: String::new(),
        kind: String::new(),
    };
    assert!(verify_warm_copy(&root.join("warm"), &record).is_err());
    for id in ["", "../world", "1/2"] {
        saved.snapshot_id = id.to_string();
        assert!(
            upload_snapshot(&store, &root.join("warm"), &saved).is_err(),
            "{id}"
        );
    }
    assert!(!store.root.exists());
    fs::remove_dir_all(root).unwrap();
}
