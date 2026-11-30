#[path = "../tests/mock_s3/mod.rs"]
mod mock_s3;

use std::path::Path;

use mock_s3::MockS3Store;
use talus_ops::policy::SaveReason;
use talus_ops::s3::upload_snapshot;
use talus_ops::snapshot::save_snapshot;

/** Drill helper: saves a world and uploads it to the mock S3 folder. */
fn main() -> std::io::Result<()> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let [world, warm, mock_s3_folder] = &arguments[..] else {
        return Err(std::io::Error::other(
            "usage: drill_seed <world> <warm> <mock-s3-folder>",
        ));
    };
    let warm = Path::new(warm);
    let saved = save_snapshot(Path::new(world), warm, SaveReason::Manual)?;
    let store = MockS3Store {
        root: mock_s3_folder.into(),
    };
    let record = upload_snapshot(&store, warm, &saved)?;
    println!("uploaded snapshot {}", record.id);
    Ok(())
}
