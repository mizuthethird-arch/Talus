use std::path::PathBuf;
use talus_content::validate::validate_pack;

fn violations(pack: &str) -> Vec<String> {
    validate_pack(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/packs")
            .join(pack),
    )
}

#[test]
fn rejects_an_unknown_field() {
    assert_eq!(
        violations("unknown-field"),
        ["\"typo.boss\" line 3: unknown field"]
    );
}

#[test]
fn rejects_an_oversized_string() {
    assert_eq!(
        violations("oversized-string"),
        ["\"long.quest\" line 2: value is too long"]
    );
}

#[test]
fn rejects_a_command_string() {
    assert_eq!(
        violations("command-string"),
        ["\"sneaky.quest\" line 3: command string or server operator"]
    );
}
