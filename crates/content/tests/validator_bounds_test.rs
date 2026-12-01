use std::fs;
use std::path::{Path, PathBuf};
use talus_content::validate::validate_pack;

fn pack(label: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("talus_bounds_{label}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    for (name, body) in files {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }
    root
}

fn check(root: &Path) -> Vec<String> {
    let violations = validate_pack(root);
    fs::remove_dir_all(root).unwrap();
    violations
}

#[test]
fn accepts_a_string_at_the_limit_counted_in_characters() {
    let body = format!("id = q\ntitle = {}\n", "é".repeat(64));
    assert!(check(&pack("at_limit", &[("a.quest", &body)])).is_empty());
}

#[test]
fn bounds_every_string() {
    for (key, limit) in [
        ("id", 64),
        ("description", 256),
        ("objective", 256),
        ("reward_xp", 10),
    ] {
        let body = format!("{key} = {}\n", "1".repeat(limit + 1));
        let violations = check(&pack(key, &[("a.quest", &body)]));
        assert_eq!(
            violations,
            ["\"a.quest\" line 1: value is too long"],
            "{key}"
        );
    }
}

#[test]
fn bounds_every_list() {
    for (file, line, limit) in [
        ("a.quest", "objective = travel:a:b", 16),
        ("a.boss", "phase = 1:a:1.0:red:6", 8),
        ("a.boss", "loot = minecraft:stone:1:1:1.0", 32),
        ("a.manifest", "pack = a@1", 32),
        ("a.manifest", "news = x", 20),
    ] {
        let body = format!("{line}\n").repeat(limit + 1);
        let violations = check(&pack("list", &[(file, &body)]));
        let expected = format!("\"{file}\" line {}: too many entries", limit + 1);
        assert_eq!(violations, [expected], "{line}");
    }
}

#[test]
fn bounds_file_size_and_line_count() {
    let big = format!("id = q\ntitle = Q\n#{}\n", "x".repeat(64 * 1024));
    assert_eq!(
        check(&pack("big", &[("a.quest", &big)])),
        ["\"a.quest\": file is too large"]
    );
    let tall = format!("id = q\ntitle = Q\n{}", "\n".repeat(200));
    assert_eq!(
        check(&pack("tall", &[("a.quest", &tall)])),
        ["\"a.quest\": too many lines"]
    );
}

#[test]
fn bounds_the_number_of_entries_in_a_folder() {
    let root = pack("many", &[]);
    for index in 0..201 {
        fs::write(root.join(format!("{index}.quest")), "id = q\ntitle = Q").unwrap();
    }
    assert_eq!(check(&root), ["folder has too many entries"]);
}

#[test]
fn bounds_folder_depth() {
    let root = pack("deep", &[("a/b/c/d/e/f.quest", "id = q\ntitle = Q")]);
    assert_eq!(check(&root), ["folders are nested too deeply"]);
}

#[test]
fn rejects_an_empty_or_missing_pack() {
    assert_eq!(check(&pack("empty", &[])), ["pack is empty"]);
    assert_eq!(
        validate_pack(Path::new("does-not-exist")),
        ["folder cannot be read"]
    );
}

#[test]
fn rejects_unknown_file_types_and_invalid_content() {
    for (name, body, reason) in [
        ("run.sh", "x", ": unknown file type"),
        ("noextension", "x", ": unknown file type"),
        ("a.quest", "garbage", " line 1: expected key = value"),
        ("a.quest", "id = a\nid = b", " line 2: duplicate field"),
        ("a.quest", "id = a", ": invalid values"),
        ("live", "current = 1", ""),
    ] {
        let violations = check(&pack("kinds", &[(name, body)]));
        let expected: Vec<String> = (!reason.is_empty())
            .then(|| format!("\"{name}\"{reason}"))
            .into_iter()
            .collect();
        assert_eq!(violations, expected, "{name} {body}");
    }
}

#[test]
fn rejects_files_that_are_not_text() {
    let root = pack("binary", &[]);
    fs::write(root.join("a.quest"), [0xff, 0xfe]).unwrap();
    assert_eq!(check(&root), ["\"a.quest\": not readable UTF-8 text"]);
}

#[cfg(unix)]
#[test]
fn rejects_links() {
    let root = pack("link", &[]);
    std::os::unix::fs::symlink("/etc/hostname", root.join("a.quest")).unwrap();
    assert_eq!(
        check(&root),
        ["\"a.quest\": links and special files are not allowed"]
    );
}
