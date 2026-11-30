use std::path::PathBuf;
use talus_content::drops::{ContentDrops, parse_content_manifest};

#[test]
fn shipped_manifest_is_valid() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/manifests");
    let manifest = ContentDrops::new(directory).manifest(1).unwrap();
    assert_eq!(manifest.date, "2026-11-30");
}

#[test]
fn accepts_a_leap_day() {
    assert!(parse_content_manifest("version = 1\ndate = 2028-02-29\nnews = x").is_ok());
}

#[test]
fn rejects_invalid_manifests() {
    let long_news = format!("version = 1\ndate = 2026-01-01\nnews = {}", "a".repeat(257));
    let many_news = format!(
        "version = 1\ndate = 2026-01-01\n{}",
        "news = x\n".repeat(21)
    );
    for input in [
        "",
        "garbage",
        "date = 2026-01-01\nnews = x",
        "version = 1\nnews = x",
        "version = 1\ndate = 2026-01-01",
        "version = 0\ndate = 2026-01-01\nnews = x",
        "version = ../1\ndate = 2026-01-01\nnews = x",
        "version = 1\nversion = 2\ndate = 2026-01-01\nnews = x",
        "version = 1\ndate = 2026-02-29\nnews = x",
        "version = 1\ndate = 2026-04-31\nnews = x",
        "version = 1\ndate = 2026-13-01\nnews = x",
        "version = 1\ndate = 2026-01-00\nnews = x",
        "version = 1\ndate = 2026-1-001\nnews = x",
        "version = 1\ndate = 2026-01-01\nnews = x\nextra = y",
        "version = 1\ndate = 2026-01-01\nnews = x\npack = noversion",
        "version = 1\ndate = 2026-01-01\nnews = x\npack = a@1\npack = a@2",
        "version = 1\ndate = 2026-01-01\nnews = \u{a7}kx",
        "version = 1\ndate = 2026-01-01\nnews = ",
        long_news.as_str(),
        many_news.as_str(),
    ] {
        assert!(parse_content_manifest(input).is_err(), "{input:?}");
    }
}
