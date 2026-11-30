mod mock_s3;

use mock_s3::MockS3Store;
use std::fs;
use talus_ops::policy::SaveReason;
use talus_ops::s3::{download_snapshot, upload_snapshot};
use talus_ops::snapshot::save_snapshot;

#[test]
fn a_snapshot_survives_upload_and_download_unchanged() {
    let root = std::env::temp_dir().join(format!("talus_ops_round_trip_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let world = root.join("world");
    fs::create_dir_all(world.join("region")).unwrap();
    fs::write(world.join("level.dat"), "level").unwrap();
    fs::write(world.join("region/r.0.0.mca"), [0u8, 1, 255]).unwrap();
    let saved = save_snapshot(&world, &root.join("warm"), SaveReason::Manual).unwrap();
    let store = MockS3Store {
        root: root.join("s3"),
    };

    let record = upload_snapshot(&store, &root.join("warm"), &saved).unwrap();
    download_snapshot(&store, &record, &root.join("restored")).unwrap();

    for file in ["level.dat", "region/r.0.0.mca"] {
        assert_eq!(
            fs::read(root.join("restored").join(file)).unwrap(),
            fs::read(world.join(file)).unwrap(),
            "{file}"
        );
    }
    fs::remove_dir_all(root).unwrap();
}
