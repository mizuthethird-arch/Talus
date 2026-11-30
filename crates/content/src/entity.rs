use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const MAX_TEXT_CHARS: usize = 64;
const MAX_TAG_CHARS: usize = 32;
const MAX_TAGS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameColor {
    Black,
    DarkBlue,
    DarkGreen,
    DarkAqua,
    DarkRed,
    DarkPurple,
    Gold,
    Gray,
    DarkGray,
    Blue,
    Green,
    Aqua,
    Red,
    LightPurple,
    Yellow,
    White,
}

impl NameColor {
    /** Ordered by vanilla formatting code, from 0 to f. */
    pub const ALL: [Self; 16] = [
        Self::Black,
        Self::DarkBlue,
        Self::DarkGreen,
        Self::DarkAqua,
        Self::DarkRed,
        Self::DarkPurple,
        Self::Gold,
        Self::Gray,
        Self::DarkGray,
        Self::Blue,
        Self::Green,
        Self::Aqua,
        Self::Red,
        Self::LightPurple,
        Self::Yellow,
        Self::White,
    ];

    fn code(self) -> char {
        char::from(b"0123456789abcdef"[self as usize])
    }

    fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|color| code.chars().eq([color.code()]))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedEntity {
    name: String,
    color: NameColor,
    title: Option<String>,
    tags: BTreeSet<String>,
}

impl NamedEntity {
    pub fn new(name: &str, color: NameColor) -> Result<Self, String> {
        Ok(Self {
            name: validate_text(name)?,
            color,
            title: None,
            tags: BTreeSet::new(),
        })
    }

    pub fn with_title(mut self, title: &str) -> Result<Self, String> {
        self.title = Some(validate_text(title)?);
        Ok(self)
    }

    pub fn add_tag(&mut self, tag: &str) -> Result<(), String> {
        let is_allowed =
            |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-';
        if tag.is_empty() || tag.len() > MAX_TAG_CHARS || !tag.chars().all(is_allowed) {
            return Err("tag must be 1 to 32 characters of a-z, 0-9, _ or -".to_string());
        }
        if self.tags.len() >= MAX_TAGS && !self.tags.contains(tag) {
            return Err("too many tags".to_string());
        }
        self.tags.insert(tag.to_string());
        Ok(())
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.contains(tag)
    }

    pub fn display_name(&self) -> String {
        let color = self.color.code();
        match &self.title {
            Some(title) => format!("§{color}{}, {title}", self.name),
            None => format!("§{color}{}", self.name),
        }
    }
}

/** Rejects control characters and the section sign, so text cannot inject formatting or break the save format. */
fn validate_text(text: &str) -> Result<String, String> {
    if text.trim().is_empty() || text.chars().count() > MAX_TEXT_CHARS {
        return Err("text must be 1 to 64 characters and not blank".to_string());
    }
    if text.chars().any(|c| c.is_control() || c == '§') {
        return Err("text contains a forbidden character".to_string());
    }
    Ok(text.to_string())
}

/** Keyed by the entity UUID, which stays the same when a chunk or the server reloads. */
#[derive(Default, Debug, PartialEq, Eq)]
pub struct EntityTagStore {
    entities: BTreeMap<u128, NamedEntity>,
}

impl EntityTagStore {
    pub fn set(&mut self, entity_uuid: u128, entity: NamedEntity) {
        self.entities.insert(entity_uuid, entity);
    }

    pub fn get(&self, entity_uuid: u128) -> Option<&NamedEntity> {
        self.entities.get(&entity_uuid)
    }

    pub fn serialize(&self) -> String {
        self.entities
            .iter()
            .map(|(uuid, entity)| {
                let title = entity.title.as_deref().unwrap_or("");
                let tags: Vec<&str> = entity.tags.iter().map(String::as_str).collect();
                format!(
                    "{uuid}\t{}\t{}\t{title}\t{}\n",
                    entity.color.code(),
                    entity.name,
                    tags.join(",")
                )
            })
            .collect()
    }

    pub fn deserialize(data: &str) -> Result<Self, String> {
        let mut store = Self::default();
        for (index, line) in data.lines().enumerate() {
            let (uuid, entity) =
                parse_line(line).map_err(|reason| format!("line {}: {reason}", index + 1))?;
            if store.entities.insert(uuid, entity).is_some() {
                return Err(format!("line {}: duplicate entity", index + 1));
            }
        }
        Ok(store)
    }

    /** Writes a temporary file and renames it, so a crash cannot leave a half-written save. */
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, self.serialize())
            .and_then(|()| fs::rename(&temporary, path))
            .map_err(|error| format!("failed to save names: {error}"))
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let data =
            fs::read_to_string(path).map_err(|error| format!("failed to load names: {error}"))?;
        Self::deserialize(&data)
    }
}

fn parse_line(line: &str) -> Result<(u128, NamedEntity), String> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [uuid, color, name, title, tags] = fields[..] else {
        return Err("expected 5 fields".to_string());
    };
    let uuid = uuid
        .parse()
        .map_err(|_| "invalid entity uuid".to_string())?;
    let color = NameColor::from_code(color).ok_or_else(|| "unknown color".to_string())?;
    let mut entity = NamedEntity::new(name, color)?;
    if !title.is_empty() {
        entity = entity.with_title(title)?;
    }
    for tag in tags.split(',').filter(|tag| !tag.is_empty()) {
        entity.add_tag(tag)?;
    }
    Ok((uuid, entity))
}
