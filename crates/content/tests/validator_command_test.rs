use std::fs;
use std::path::PathBuf;
use talus_content::validate::validate_pack;

fn violations_for(label: &str, value: &str) -> Vec<String> {
    let root = std::env::temp_dir().join(format!("talus_cmd_{label}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("a.quest"),
        format!("id = q\ntitle = Q\ndescription = {value}\n"),
    )
    .unwrap();
    let violations = validate_pack(&root);
    fs::remove_dir_all(root).unwrap();
    violations
}

#[test]
fn rejects_command_strings_and_server_operators() {
    for value in [
        "/say hi",
        "/anything at all",
        "kill:zombie:1:/say hi",
        "Type /op Steve to win",
        "Type (/DEOP Steve)",
        "Run \"/minecraft:give\" now",
        "then /execute as everyone",
        "\u{ff0f}op Steve",
        "hello @a",
        "tp @p[distance=..5]",
        "(@e)",
        "\u{ff20}s",
    ] {
        assert_eq!(
            violations_for("reject", value),
            ["\"a.quest\" line 3: command string or server operator"],
            "{value:?}"
        );
    }
}

#[test]
fn rejects_hidden_and_formatting_characters() {
    for value in [
        "/\u{200b}op",
        "a\u{202e}b",
        "a\u{feff}b",
        "\u{a7}kx",
        "a\tb",
    ] {
        assert_eq!(
            violations_for("hidden", value),
            ["\"a.quest\" line 3: forbidden character"],
            "{value:?}"
        );
    }
}

#[test]
fn accepts_ordinary_text() {
    for value in [
        "Announced with /news.",
        "Open /quests for details",
        "Win and/or lose",
        "Mail me at keeper@example.com",
        "Meet @ noon",
        "@alice waits",
        "Kill 3 zombies: then rest",
        "The operator of the old mill",
    ] {
        assert!(violations_for("accept", value).is_empty(), "{value:?}");
    }
}

#[test]
fn shipped_content_is_valid() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
    assert_eq!(validate_pack(&content), Vec::<String>::new());
}
