use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use talus_contract::{
    CommandHandler, CommandInvocation, CommandResult, CommandSpec, Plugin, PluginContext,
    PluginRegistrar,
};

use crate::PackRegistry;

const MAX_NEWS_LINES: usize = 20;
const MAX_NEWS_CHARS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentManifest {
    pub version: u32,
    pub date: String,
    pub packs: BTreeMap<String, String>,
    pub news: Vec<String>,
}

pub fn parse_content_manifest(input: &str) -> Result<ContentManifest, String> {
    let mut version = None;
    let mut date = None;
    let mut packs = BTreeMap::new();
    let mut news = Vec::new();

    for (key, value) in key_values(input)? {
        match key {
            "version" if version.is_none() => version = Some(parse_version(value)?),
            "date" if date.is_none() => date = Some(validate_date(value)?),
            "pack" => {
                let (id, pack_version) = value
                    .split_once('@')
                    .filter(|(id, pack_version)| !id.is_empty() && !pack_version.is_empty())
                    .ok_or_else(|| "pack must be id@version".to_string())?;
                if packs
                    .insert(id.to_string(), pack_version.to_string())
                    .is_some()
                {
                    return Err("duplicate pack in manifest".to_string());
                }
            }
            "news" => news.push(validate_news(value)?),
            _ => return Err("unknown or duplicate manifest field".to_string()),
        }
    }
    if news.is_empty() || news.len() > MAX_NEWS_LINES {
        return Err("manifest needs 1 to 20 news lines".to_string());
    }

    Ok(ContentManifest {
        version: version.ok_or_else(|| "missing version".to_string())?,
        date: date.ok_or_else(|| "missing date".to_string())?,
        packs,
        news,
    })
}

fn key_values(input: &str) -> Result<Vec<(&str, &str)>, String> {
    input
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            line.split_once('=')
                .map(|(key, value)| (key.trim(), value.trim()))
                .ok_or_else(|| "expected key = value".to_string())
        })
        .collect()
}

fn parse_version(value: &str) -> Result<u32, String> {
    value
        .parse()
        .ok()
        .filter(|version| *version > 0)
        .ok_or_else(|| "version must be a positive number".to_string())
}

fn validate_date(value: &str) -> Result<String, String> {
    let invalid = || "date must be a real YYYY-MM-DD date".to_string();
    let has_shape = value.len() == 10
        && value.bytes().enumerate().all(|(index, byte)| match index {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if !has_shape {
        return Err(invalid());
    }
    let number = |text: &str| text.parse::<u32>().map_err(|_| invalid());
    let year = number(&value[..4])?;
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match number(&value[5..7])? {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap => 29,
        2 => 28,
        _ => return Err(invalid()),
    };
    if !(1..=days_in_month).contains(&number(&value[8..])?) {
        return Err(invalid());
    }
    Ok(value.to_string())
}

fn validate_news(value: &str) -> Result<String, String> {
    let is_forbidden = value.chars().any(|c| c.is_control() || c == '§');
    if value.is_empty() || value.chars().count() > MAX_NEWS_CHARS || is_forbidden {
        return Err("invalid news line".to_string());
    }
    Ok(value.to_string())
}

/** The folder holds one `<version>.manifest` per drop and a `live` pointer, replaced by rename; callers must not apply or roll back concurrently. */
#[derive(Clone, Debug)]
pub struct ContentDrops {
    directory: PathBuf,
}

#[derive(Default)]
struct LivePointer {
    current: Option<u32>,
    previous: Option<u32>,
}

impl ContentDrops {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    pub fn manifest(&self, version: u32) -> Result<ContentManifest, String> {
        let path = self.directory.join(format!("{version}.manifest"));
        let input = fs::read_to_string(path)
            .map_err(|error| format!("failed to read manifest {version}: {error}"))?;
        let manifest = parse_content_manifest(&input)?;
        if manifest.version != version {
            return Err("manifest version does not match its file name".to_string());
        }
        Ok(manifest)
    }

    pub fn live(&self) -> Result<Option<ContentManifest>, String> {
        self.pointer()?
            .current
            .map(|version| self.manifest(version))
            .transpose()
    }

    pub fn apply(&self, version: u32, packs: &PackRegistry) -> Result<(), String> {
        self.require_packs(version, packs)?;
        let previous = self.pointer()?.current;
        if previous == Some(version) {
            return Err("manifest is already live".to_string());
        }
        self.write_pointer(&LivePointer {
            current: Some(version),
            previous,
        })
    }

    pub fn rollback(&self, packs: &PackRegistry) -> Result<(), String> {
        let version = self
            .pointer()?
            .previous
            .ok_or_else(|| "no previous manifest to roll back to".to_string())?;
        self.require_packs(version, packs)?;
        self.write_pointer(&LivePointer {
            current: Some(version),
            previous: None,
        })
    }

    fn require_packs(&self, version: u32, packs: &PackRegistry) -> Result<(), String> {
        for (id, pack_version) in self.manifest(version)?.packs {
            let is_loaded = packs
                .get(&id)
                .is_some_and(|pack| pack.manifest.version == pack_version);
            if !is_loaded {
                return Err(format!(
                    "pack '{id}' version '{pack_version}' is not loaded"
                ));
            }
        }
        Ok(())
    }

    fn pointer(&self) -> Result<LivePointer, String> {
        let input = match fs::read_to_string(self.directory.join("live")) {
            Ok(input) => input,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(LivePointer::default());
            }
            Err(error) => return Err(format!("failed to read live pointer: {error}")),
        };
        let mut pointer = LivePointer::default();
        for (key, value) in key_values(&input)? {
            match key {
                "current" => pointer.current = Some(parse_version(value)?),
                "previous" => pointer.previous = Some(parse_version(value)?),
                _ => return Err("unknown live pointer field".to_string()),
            }
        }
        if pointer.current.is_none() {
            return Err("live pointer has no current version".to_string());
        }
        Ok(pointer)
    }

    fn write_pointer(&self, pointer: &LivePointer) -> Result<(), String> {
        let mut output = String::new();
        for (key, version) in [("current", pointer.current), ("previous", pointer.previous)] {
            if let Some(version) = version {
                output.push_str(&format!("{key} = {version}\n"));
            }
        }
        let temporary = self.directory.join("live.tmp");
        fs::write(&temporary, output)
            .and_then(|()| fs::rename(&temporary, self.directory.join("live")))
            .map_err(|error| format!("failed to write live pointer: {error}"))
    }
}

pub struct NewsPlugin {
    drops: ContentDrops,
}

impl NewsPlugin {
    pub fn new(drops: ContentDrops) -> Self {
        Self { drops }
    }
}

impl Plugin for NewsPlugin {
    fn name(&self) -> &'static str {
        "talus-news"
    }

    fn register(&mut self, registrar: &mut dyn PluginRegistrar) {
        registrar.command(
            CommandSpec {
                name: "news",
                description: "Show the latest content news.",
                usage: "/news",
            },
            Box::new(NewsCommandHandler {
                drops: self.drops.clone(),
            }),
        );
    }
}

struct NewsCommandHandler {
    drops: ContentDrops,
}

impl CommandHandler for NewsCommandHandler {
    fn on_command(
        &mut self,
        invocation: &CommandInvocation<'_>,
        context: &PluginContext<'_>,
    ) -> CommandResult {
        let send = |message: &str| context.players().send_message(invocation.player, message);
        match self.drops.live() {
            Ok(Some(manifest)) => {
                send(&format!(
                    "News {} (drop {})",
                    manifest.date, manifest.version
                ));
                for line in &manifest.news {
                    send(&format!("- {line}"));
                }
                CommandResult::Handled
            }
            Ok(None) => {
                send("No news yet.");
                CommandResult::Handled
            }
            Err(_) => {
                send("News is unavailable right now.");
                CommandResult::Failed("news unavailable")
            }
        }
    }
}
