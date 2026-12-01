use std::fs;
use std::path::PathBuf;
use talus_ops::manifest::{Manifest, hash_file};

const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const EMPTY_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

fn folder(label: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("talus_ops_{label}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn lists_every_file_with_its_sha256_and_size_in_path_order() {
    let root = folder("manifest");
    fs::create_dir_all(root.join("region")).unwrap();
    fs::write(root.join("region/empty"), "").unwrap();
    fs::write(root.join("abc"), "abc").unwrap();

    let manifest = Manifest::of_folder(&root).unwrap();

    let expected = format!("{ABC_SHA256}\t3\tabc\n{EMPTY_SHA256}\t0\tregion/empty\n");
    assert_eq!(manifest.to_text(), expected);
    assert_eq!(manifest.total_size(), 3);
    assert_eq!(Manifest::parse(&expected).unwrap(), manifest);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn hashes_a_file_larger_than_the_read_buffer() {
    let root = folder("large");
    fs::write(root.join("a"), vec![b'a'; 1_000_000]).unwrap();
    assert_eq!(
        hash_file(&root.join("a")).unwrap(),
        (
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0".to_string(),
            1_000_000
        )
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_corrupt_or_hostile_manifest_lines() {
    let line = |hash: &str, size: &str, path: &str| format!("{hash}\t{size}\t{path}\n");
    let upper = ABC_SHA256.to_uppercase();
    for text in [
        "garbage\n".to_string(),
        line("abc", "3", "a"),
        line(&upper, "3", "a"),
        line(ABC_SHA256, "-1", "a"),
        line(ABC_SHA256, "3", ""),
        line(ABC_SHA256, "3", "/etc/passwd"),
        line(ABC_SHA256, "3", "../escape"),
        line(ABC_SHA256, "3", "a/../../escape"),
        line(ABC_SHA256, "3", "./a"),
        line(ABC_SHA256, "3", "a//b"),
        line(ABC_SHA256, "3", "a\\b"),
        line(ABC_SHA256, "3", "a\u{0}b"),
        line(ABC_SHA256, "3", "a\textra"),
        line(ABC_SHA256, "3", "a").repeat(2),
        line(ABC_SHA256, &u64::MAX.to_string(), "a") + &line(ABC_SHA256, "1", "b"),
    ] {
        assert!(Manifest::parse(&text).is_err(), "{text:?}");
    }
}

#[cfg(unix)]
#[test]
fn refuses_links_and_names_that_would_break_the_manifest() {
    let root = folder("bad_names");
    std::os::unix::fs::symlink("/etc/hostname", root.join("link")).unwrap();
    assert!(Manifest::of_folder(&root).is_err());
    fs::remove_file(root.join("link")).unwrap();
    fs::write(root.join("a\nb"), "x").unwrap();
    assert!(Manifest::of_folder(&root).is_err());
    fs::remove_dir_all(root).unwrap();
}
