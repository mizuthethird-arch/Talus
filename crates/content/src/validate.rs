use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::Path;

use crate::boss::parse_boss_definition;
use crate::drops::parse_content_manifest;
use crate::parse_manifest;
use crate::quest::parse_quest_definition;
use crate::structure::parse_structure_definition;

const MAX_FILE_BYTES: u64 = 64 * 1024;
const MAX_LINES: usize = 200;
const MAX_ENTRIES: usize = 200;
const MAX_DEPTH: usize = 4;

const NUMBER: usize = 10;
const NAME: usize = 64;
const TEXT: usize = 256;

struct Field {
    key: &'static str,
    max_chars: usize,
    max_count: usize,
}

const fn single(key: &'static str, max_chars: usize) -> Field {
    list(key, max_chars, 1)
}

const fn list(key: &'static str, max_chars: usize, max_count: usize) -> Field {
    Field {
        key,
        max_chars,
        max_count,
    }
}

const PACK_FIELDS: &[Field] = &[
    single("id", NAME),
    single("version", NAME),
    single("name", NAME),
    single("entry", NAME),
];

const QUEST_FIELDS: &[Field] = &[
    single("id", NAME),
    single("title", NAME),
    single("description", TEXT),
    single("reward_xp", NUMBER),
    list("objective", TEXT, 16),
];

const BOSS_FIELDS: &[Field] = &[
    single("id", NAME),
    single("name", NAME),
    single("base_entity", NAME),
    single("spawn_title", NAME),
    single("max_health", NUMBER),
    single("loot_rolls", NUMBER),
    list("phase", TEXT, 8),
    list("loot", TEXT, 32),
];

const STRUCTURE_FIELDS: &[Field] = &[
    single("width", NUMBER),
    single("depth", NUMBER),
    single("height", NUMBER),
    single("chests", NUMBER),
    single("loot_table", NAME),
];

const DROP_FIELDS: &[Field] = &[
    single("version", NUMBER),
    single("date", NUMBER),
    list("pack", TEXT, 32),
    list("news", TEXT, 20),
];

const POINTER_FIELDS: &[Field] = &[single("current", NUMBER), single("previous", NUMBER)];

type Parser = fn(&str) -> Result<(), String>;

/** Unknown file types get no schema, so they are rejected. */
fn schema_for(file_name: &str) -> Option<(&'static [Field], Parser)> {
    if file_name == "pack.manifest" {
        return Some((PACK_FIELDS, |text| parse_manifest(text).map(drop)));
    }
    if file_name == "live" {
        return Some((POINTER_FIELDS, |_| Ok(())));
    }
    match file_name.rsplit_once('.')?.1 {
        "quest" => Some((QUEST_FIELDS, |text| parse_quest_definition(text).map(drop))),
        "boss" => Some((BOSS_FIELDS, |text| parse_boss_definition(text).map(drop))),
        "structure" => Some((STRUCTURE_FIELDS, |text| {
            parse_structure_definition(text).map(drop)
        })),
        "manifest" => Some((DROP_FIELDS, |text| parse_content_manifest(text).map(drop))),
        _ => None,
    }
}

/** Returns one line per violation and never echoes file content; an empty list means the pack is valid. */
pub fn validate_pack(root: &Path) -> Vec<String> {
    let mut violations = Vec::new();
    validate_directory(root, root, 0, &mut violations);
    violations
}

fn validate_directory(root: &Path, directory: &Path, depth: usize, violations: &mut Vec<String>) {
    if depth > MAX_DEPTH {
        violations.push("folders are nested too deeply".to_string());
        return;
    }
    let entries = fs::read_dir(directory).and_then(|entries| {
        entries
            .take(MAX_ENTRIES + 1)
            .collect::<Result<Vec<_>, _>>()
    });
    let Ok(mut entries) = entries else {
        violations.push("folder cannot be read".to_string());
        return;
    };
    if entries.len() > MAX_ENTRIES {
        violations.push("folder has too many entries".to_string());
        return;
    }
    if entries.is_empty() && depth == 0 {
        violations.push("pack is empty".to_string());
    }
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let name = format!("{:?}", path.strip_prefix(root).unwrap_or(&path));
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => validate_directory(root, &path, depth + 1, violations),
            Ok(kind) if kind.is_file() => {
                if let Err(reason) = validate_file(&path) {
                    violations.push(format!("{name}{reason}"));
                }
            }
            _ => violations.push(format!("{name}: links and special files are not allowed")),
        }
    }
}

fn validate_file(path: &Path) -> Result<(), String> {
    let (fields, parse) = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(schema_for)
        .ok_or_else(|| ": unknown file type".to_string())?;
    let text = read_bounded(path)?;
    if text.lines().count() > MAX_LINES {
        return Err(": too many lines".to_string());
    }
    validate_fields(&text, fields)?;
    parse(&text).map_err(|_| ": invalid values".to_string())
}

fn read_bounded(path: &Path) -> Result<String, String> {
    let unreadable = |_| ": not readable UTF-8 text".to_string();
    let mut text = String::new();
    fs::File::open(path)
        .map_err(unreadable)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(unreadable)?;
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(": file is too large".to_string());
    }
    Ok(text)
}

fn validate_fields(text: &str, fields: &[Field]) -> Result<(), String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for (index, line) in text.lines().map(str::trim).enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fail = |reason: &str| format!(" line {}: {reason}", index + 1);
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| fail("expected key = value"))?;
        let field = fields
            .iter()
            .find(|field| field.key == key.trim())
            .ok_or_else(|| fail("unknown field"))?;
        if value.trim().chars().count() > field.max_chars {
            return Err(fail("value is too long"));
        }
        let count = counts.entry(field.key).or_default();
        *count += 1;
        if *count > field.max_count {
            let reason = if field.max_count == 1 {
                "duplicate field"
            } else {
                "too many entries"
            };
            return Err(fail(reason));
        }
    }
    Ok(())
}
