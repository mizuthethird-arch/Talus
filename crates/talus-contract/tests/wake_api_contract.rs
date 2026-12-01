use std::fs;
use std::path::PathBuf;

fn read_wake_api_doc() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/contracts/wake-api.md");
    fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()))
}

#[test]
fn wake_api_contract_defines_join_status_and_shutdown() {
    let doc = read_wake_api_doc();
    let lower = doc.to_ascii_lowercase();

    for required in [
        "join",
        "status",
        "shutdown",
        "request",
        "response",
        "player_uuid",
        "player_name",
        "state",
        "reason",
    ] {
        assert!(
            lower.contains(required),
            "docs/contracts/wake-api.md must define '{required}'"
        );
    }
}

#[test]
fn wake_api_contract_defines_error_table_and_codes() {
    let doc = read_wake_api_doc();
    let lower = doc.to_ascii_lowercase();

    for required in [
        "waking",
        "at capacity",
        "denied",
        "boot failed",
        "WAKING",
        "AT_CAPACITY",
        "DENIED",
        "BOOT_FAILED",
    ] {
        let haystack = if required.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
            &doc
        } else {
            &lower
        };
        assert!(
            haystack.contains(required),
            "docs/contracts/wake-api.md error table must define '{required}'"
        );
    }
}
