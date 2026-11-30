use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::boss::parse_boss_definition;
use crate::drops::parse_content_manifest;
use crate::quest::parse_quest_definition;
use crate::structure::parse_structure_definition;
use crate::parse_manifest;

struct Field {
    key: &'static str,
    is_list: bool,
}

const fn single(key: &'static str) -> Field {
    Field {
        key,
        is_list: false,
    }
}

const fn list(key: &'static str) -> Field {
    Field { key, is_list: true }
}

const PACK_FIELDS: &[Field] = &[
    single("id"),
    single("version"),
    single("name"),
    single("entry"),
];

const QUEST_FIELDS: &[Field] = &[
    single("id"),
    single("title"),
    single("description"),
    single("reward_xp"),
    list("objective"),
];

const BOSS_FIELDS: &[Field] = &[
    single("id"),
    single("name"),
    single("base_entity"),
    single("spawn_title"),
    single("max_health"),
    single("loot_rolls"),
    list("phase"),
    list("loot"),
];

const STRUCTURE_FIELDS: &[Field] = &[
    single("width"),
    single("depth"),
    single("height"),
    single("chests"),
    single("loot_table"),
];

const DROP_FIELDS: &[Field] = &[single("version"), single("date"), list("pack"), list("news")];

const POINTER_FIELDS: &[Field] = &[single("current"), single("previous")];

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
    validate_directory(root, root, &mut violations);
    violations
}

fn validate_directory(root: &Path, directory: &Path, violations: &mut Vec<String>) {
    let entries = fs::read_dir(directory).and_then(Iterator::collect::<Result<Vec<_>, _>>);
    let Ok(mut entries) = entries else {
        violations.push("folder cannot be read".to_string());
        return;
    };
    if entries.is_empty() && directory == root {
        violations.push("pack is empty".to_string());
    }
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let name = format!("{:?}", path.strip_prefix(root).unwrap_or(&path));
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => validate_directory(root, &path, violations),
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
    let text = fs::read_to_string(path).map_err(|_| ": not readable UTF-8 text".to_string())?;
    validate_fields(&text, fields)?;
    parse(&text).map_err(|_| ": invalid values".to_string())
}

fn validate_fields(text: &str, fields: &[Field]) -> Result<(), String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for (index, line) in text.lines().map(str::trim).enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fail = |reason: &str| format!(" line {}: {reason}", index + 1);
        let (key, _value) = line
            .split_once('=')
            .ok_or_else(|| fail("expected key = value"))?;
        let field = fields
            .iter()
            .find(|field| field.key == key.trim())
            .ok_or_else(|| fail("unknown field"))?;
        let count = counts.entry(field.key).or_default();
        *count += 1;
        if *count > 1 && !field.is_list {
            return Err(fail("duplicate field"));
        }
    }
    Ok(())
}
