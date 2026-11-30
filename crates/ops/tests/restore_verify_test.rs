mod mock_s3;

use mock_s3::MockS3Store;
use std::fs;
use std::path::PathBuf;
use talus_ops::manifest::{Manifest, hash_text};
use talus_ops::policy::SaveReason;
use talus_ops::s3::{SnapshotRecord, download_snapshot, upload_snapshot, verify_warm_copy};
use talus_ops::snapshot::save_snapshot;

struct Uploaded {
    root: PathBuf,
    store: MockS3Store,
    record: SnapshotRecord,
}

impl Uploaded {
    fn new(label: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("talus_ops_re_{label}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let world = root.join("world");
        fs::create_dir_all(world.join("region/nested")).unwrap();
        fs::write(world.join("level.dat"), "level").unwrap();
        fs::write(world.join("empty"), "").unwrap();
        fs::write(world.join("region/nested/r.mca"), vec![7u8; 300_000]).unwrap();
        let saved = save_snapshot(&world, &root.join("warm"), SaveReason::Manual).unwrap();
        let store = MockS3Store {
            root: root.join("s3"),
        };
        let record = upload_snapshot(&store, &root.join("warm"), &saved).unwrap();
        Self {
            root,
            store,
            record,
        }
    }

    fn object(&self, name: &str) -> PathBuf {
        self.store.root.join(&self.record.s3_key).join(name)
    }

    fn assert_restore_fails_and_leaves_nothing(&self, record: &SnapshotRecord) {
        let destination = self.root.join("restored");
        assert!(download_snapshot(&self.store, record, &destination).is_err());
        assert!(!destination.exists());
        assert!(!self.root.join("restored.partial").exists());
    }
}

impl Drop for Uploaded {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn restored_hashes_match_the_world_and_the_warm_copy() {
    let uploaded = Uploaded::new("match");
    let destination = uploaded.root.join("restored");
    download_snapshot(&uploaded.store, &uploaded.record, &destination).unwrap();

    assert_eq!(
        Manifest::of_folder(&destination).unwrap(),
        Manifest::of_folder(&uploaded.root.join("world")).unwrap()
    );
    verify_warm_copy(&uploaded.root.join("warm"), &uploaded.record).unwrap();
}

#[test]
fn rejects_a_changed_object_of_the_same_size() {
    let uploaded = Uploaded::new("tamper");
    fs::write(uploaded.object("files/level.dat"), "LEVEL").unwrap();
    uploaded.assert_restore_fails_and_leaves_nothing(&uploaded.record);
}

#[test]
fn rejects_a_missing_object() {
    let uploaded = Uploaded::new("missing");
    fs::remove_file(uploaded.object("files/level.dat")).unwrap();
    uploaded.assert_restore_fails_and_leaves_nothing(&uploaded.record);
}

#[test]
fn rejects_a_changed_manifest() {
    let uploaded = Uploaded::new("manifest");
    fs::write(uploaded.object("manifest"), "").unwrap();
    uploaded.assert_restore_fails_and_leaves_nothing(&uploaded.record);
}

#[test]
fn rejects_an_oversized_manifest() {
    let uploaded = Uploaded::new("huge");
    fs::write(
        uploaded.object("manifest"),
        vec![b'a'; 16 * 1024 * 1024 + 1],
    )
    .unwrap();
    uploaded.assert_restore_fails_and_leaves_nothing(&uploaded.record);
}

#[test]
fn rejects_a_wrong_size_or_prefix_in_the_record() {
    let uploaded = Uploaded::new("record");
    let mut wrong_size = uploaded.record.clone();
    wrong_size.size += 1;
    uploaded.assert_restore_fails_and_leaves_nothing(&wrong_size);
    let mut wrong_prefix = uploaded.record.clone();
    wrong_prefix.s3_key = "snapshots/other/".to_string();
    uploaded.assert_restore_fails_and_leaves_nothing(&wrong_prefix);
}

#[test]
fn never_writes_outside_the_destination_for_a_hostile_manifest() {
    let uploaded = Uploaded::new("escape");
    let text = format!("{}\t0\t../escaped\n", hash_text(""));
    fs::write(uploaded.object("manifest"), &text).unwrap();
    let mut record = uploaded.record.clone();
    record.checksum = hash_text(&text);
    record.size = 0;
    uploaded.assert_restore_fails_and_leaves_nothing(&record);
    assert!(!uploaded.root.join("escaped").exists());
}

#[test]
fn never_replaces_an_existing_destination() {
    let uploaded = Uploaded::new("exists");
    let destination = uploaded.root.join("restored");
    fs::create_dir(&destination).unwrap();
    assert!(download_snapshot(&uploaded.store, &uploaded.record, &destination).is_err());
    assert_eq!(fs::read_dir(destination).unwrap().count(), 0);
}
