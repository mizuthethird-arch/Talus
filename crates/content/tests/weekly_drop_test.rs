use std::fs;
use std::path::PathBuf;
use talus_content::PackRegistry;
use talus_content::drops::ContentDrops;

fn fixture(label: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("talus_drop_{label}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("manifests")).unwrap();
    for (folder, id) in [("one", "alpha"), ("two", "beta")] {
        fs::create_dir_all(root.join("packs").join(folder)).unwrap();
        fs::write(
            root.join("packs").join(folder).join("pack.manifest"),
            format!("id = {id}\nversion = 1.0.0\nname = {id}\n"),
        )
        .unwrap();
    }
    for (version, id) in [(1, "alpha"), (2, "beta")] {
        fs::write(
            root.join("manifests").join(format!("{version}.manifest")),
            format!("version = {version}\ndate = 2026-11-0{version}\npack = {id}@1.0.0\nnews = Drop {id}\n"),
        )
        .unwrap();
    }
    root
}

#[test]
fn apply_then_rollback_restores_the_first_pack() {
    let root = fixture("rollback");
    let packs = PackRegistry::load_from_dir(&root.join("packs")).unwrap();
    let drops = ContentDrops::new(root.join("manifests"));

    drops.apply(1, &packs).unwrap();
    drops.apply(2, &packs).unwrap();
    assert!(drops.live().unwrap().unwrap().packs.contains_key("beta"));

    drops.rollback(&packs).unwrap();
    let live = drops.live().unwrap().unwrap();
    assert_eq!(live.version, 1);
    assert!(live.packs.contains_key("alpha"));
    assert!(!live.packs.contains_key("beta"));
    fs::remove_dir_all(root).unwrap();
}
