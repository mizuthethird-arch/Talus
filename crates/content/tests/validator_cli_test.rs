use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

fn run(packs: &[PathBuf]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_validate-content"))
        .args(packs)
        .output()
        .unwrap()
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/packs")
        .join(name)
}

#[test]
fn passes_the_good_pack() {
    assert_eq!(run(&[fixture("good")]).status.code(), Some(0));
}

#[test]
fn fails_each_of_the_three_bad_packs() {
    for (pack, reason) in [
        ("unknown-field", "unknown field"),
        ("oversized-string", "value is too long"),
        ("command-string", "command string or server operator"),
    ] {
        let output = run(&[fixture(pack)]);
        assert_eq!(output.status.code(), Some(1), "{pack}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(reason),
            "{pack}"
        );
    }
}

#[test]
fn one_bad_pack_fails_the_whole_run() {
    let output = run(&[fixture("command-string"), fixture("good")]);
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn fails_closed_without_arguments() {
    assert_eq!(run(&[]).status.code(), Some(2));
}

#[test]
fn a_boss_with_a_non_numeric_threshold_does_not_crash_the_validator() {
    let root = std::env::temp_dir().join(format!("talus_cli_nan_{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("a.boss"),
        "id = a\nname = A\nphase = 1:a:1.0:red:6\nphase = 2:b:NaN:red:6\n",
    )
    .unwrap();
    let code = run(std::slice::from_ref(&root)).status.code();
    fs::remove_dir_all(root).unwrap();
    assert!(matches!(code, Some(0 | 1)), "{code:?}");
}
