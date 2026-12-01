use std::fs;
use std::path::PathBuf;
use talus_content::PackRegistry;
use talus_content::drops::ContentDrops;

fn fixture(label: &str) -> (PathBuf, ContentDrops, PackRegistry) {
    let root = std::env::temp_dir().join(format!("talus_safety_{label}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("packs/one")).unwrap();
    fs::create_dir_all(root.join("manifests")).unwrap();
    fs::write(
        root.join("packs/one/pack.manifest"),
        "id = alpha\nversion = 1.0.0\nname = Alpha\n",
    )
    .unwrap();
    for (version, pack) in [
        (1, "alpha@1.0.0"),
        (2, "alpha@1.0.0"),
        (3, "ghost@1.0.0"),
        (4, "alpha@9.9.9"),
    ] {
        fs::write(
            root.join(format!("manifests/{version}.manifest")),
            format!("version = {version}\ndate = 2026-11-30\npack = {pack}\nnews = x\n"),
        )
        .unwrap();
    }
    let packs = PackRegistry::load_from_dir(&root.join("packs")).unwrap();
    let drops = ContentDrops::new(root.join("manifests"));
    (root, drops, packs)
}

fn pointer(root: &std::path::Path) -> String {
    fs::read_to_string(root.join("manifests/live")).unwrap()
}

#[test]
fn refused_apply_leaves_the_pointer_unchanged() {
    let (root, drops, packs) = fixture("refused");
    drops.apply(1, &packs).unwrap();
    let before = pointer(&root);
    for version in [3, 4, 99, 0, 1] {
        assert!(drops.apply(version, &packs).is_err(), "{version}");
        assert_eq!(pointer(&root), before);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rollback_is_refused_when_an_old_pack_is_gone() {
    let (root, drops, packs) = fixture("gone");
    drops.apply(1, &packs).unwrap();
    drops.apply(2, &packs).unwrap();
    let before = pointer(&root);
    assert!(drops.rollback(&PackRegistry::new()).is_err());
    assert_eq!(pointer(&root), before);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rollback_needs_a_previous_manifest_and_works_once() {
    let (root, drops, packs) = fixture("once");
    assert!(drops.rollback(&packs).is_err());
    drops.apply(1, &packs).unwrap();
    assert!(drops.rollback(&packs).is_err());
    drops.apply(2, &packs).unwrap();
    drops.rollback(&packs).unwrap();
    assert!(drops.rollback(&packs).is_err());
    assert_eq!(drops.live().unwrap().unwrap().version, 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn failed_pointer_write_keeps_the_old_live_manifest() {
    let (root, drops, packs) = fixture("atomic");
    drops.apply(1, &packs).unwrap();
    fs::create_dir(root.join("manifests/live.tmp")).unwrap();
    assert!(drops.apply(2, &packs).is_err());
    assert_eq!(drops.live().unwrap().unwrap().version, 1);
    fs::remove_dir_all(root).unwrap();
}
