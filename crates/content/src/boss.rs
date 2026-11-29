use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossBarColor {
    Pink,
    Blue,
    Red,
    Green,
    Yellow,
    Purple,
    White,
}

impl BossBarColor {
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "pink" => Self::Pink,
            "blue" => Self::Blue,
            "red" => Self::Red,
            "green" => Self::Green,
            "yellow" => Self::Yellow,
            "white" => Self::White,
            _ => Self::Purple,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossBarDivision {
    NoDivision,
    SixNotches,
    TenNotches,
    TwelveNotches,
    TwentyNotches,
}

impl BossBarDivision {
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "6" | "six" => Self::SixNotches,
            "10" | "ten" => Self::TenNotches,
            "12" | "twelve" => Self::TwelveNotches,
            "20" | "twenty" => Self::TwentyNotches,
            _ => Self::NoDivision,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BossPhase {
    pub phase_index: usize,
    pub name: String,
    pub health_threshold_percent: f32,
    pub bar_color: BossBarColor,
    pub bar_division: BossBarDivision,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LootDrop {
    pub item_id: String,
    pub min_count: u32,
    pub max_count: u32,
    pub chance: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LootTable {
    pub rolls: u32,
    pub drops: Vec<LootDrop>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BossDefinition {
    pub id: String,
    pub name: String,
    pub base_entity: String,
    pub spawn_title: String,
    pub max_health: f32,
    pub phases: Vec<BossPhase>,
    pub loot_table: LootTable,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BossBarView {
    pub title: String,
    pub health_percent: f32,
    pub color: BossBarColor,
    pub division: BossBarDivision,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DroppedItem {
    pub item_id: String,
    pub count: u32,
}

#[derive(Clone, Debug)]
pub struct BossInstance {
    pub definition: BossDefinition,
    pub entity_id: u32,
    pub current_health: f32,
    pub is_dead: bool,
}

impl BossInstance {
    pub fn new(definition: BossDefinition, entity_id: u32) -> Self {
        let max_health = definition.max_health;
        Self {
            definition,
            entity_id,
            current_health: max_health,
            is_dead: false,
        }
    }

    pub fn current_phase(&self) -> &BossPhase {
        let health_ratio = (self.current_health / self.definition.max_health).clamp(0.0, 1.0);
        // Find the lowest phase threshold that health_ratio is <= to
        let mut selected = &self.definition.phases[0];
        for phase in &self.definition.phases {
            if health_ratio <= phase.health_threshold_percent {
                selected = phase;
            }
        }
        selected
    }

    pub fn boss_bar(&self) -> BossBarView {
        let phase = self.current_phase();
        BossBarView {
            title: self.definition.name.clone(),
            health_percent: (self.current_health / self.definition.max_health).clamp(0.0, 1.0),
            color: phase.bar_color,
            division: phase.bar_division,
        }
    }

    pub fn spawn_title(&self) -> &str {
        &self.definition.spawn_title
    }

    pub fn name_tag(&self) -> &str {
        &self.definition.name
    }

    pub fn is_dead(&self) -> bool {
        self.is_dead
    }

    pub fn take_damage(&mut self, damage: f32) -> Vec<DroppedItem> {
        if self.is_dead {
            return Vec::new();
        }

        self.current_health -= damage;
        if self.current_health <= 0.0 {
            self.current_health = 0.0;
            self.is_dead = true;
            return self.roll_loot();
        }

        Vec::new()
    }

    fn roll_loot(&self) -> Vec<DroppedItem> {
        let mut drops = Vec::new();
        for _ in 0..self.definition.loot_table.rolls {
            for drop in &self.definition.loot_table.drops {
                if drop.chance >= 1.0 {
                    let count = (drop.min_count + drop.max_count) / 2;
                    drops.push(DroppedItem {
                        item_id: drop.item_id.clone(),
                        count: count.max(1),
                    });
                }
            }
        }
        drops
    }
}

pub fn parse_boss_definition(content: &str) -> Result<BossDefinition, String> {
    let mut id = None;
    let mut name = None;
    let mut base_entity = None;
    let mut spawn_title = None;
    let mut max_health = None;
    let mut phases = Vec::new();
    let mut loot_drops = Vec::new();
    let mut rolls = 1;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let parts: Vec<&str> = trimmed.splitn(2, '=').collect();
        if parts.len() != 2 {
            continue;
        }

        let key = parts[0].trim();
        let value = parts[1].trim();

        match key {
            "id" => id = Some(value.to_string()),
            "name" => name = Some(value.to_string()),
            "base_entity" => base_entity = Some(value.to_string()),
            "spawn_title" => spawn_title = Some(value.to_string()),
            "max_health" => {
                max_health = Some(
                    value
                        .parse::<f32>()
                        .map_err(|e| format!("invalid max_health: {e}"))?,
                );
            }
            "loot_rolls" => {
                rolls = value
                    .parse::<u32>()
                    .map_err(|e| format!("invalid loot_rolls: {e}"))?;
            }
            "phase" => {
                // format: index:name:threshold_percent:color:division
                let p_parts: Vec<&str> = value.split(':').collect();
                if p_parts.len() < 5 {
                    return Err(format!("invalid phase format: {value}"));
                }
                let phase_index = p_parts[0]
                    .parse::<usize>()
                    .map_err(|e| format!("invalid phase_index: {e}"))?;
                let phase_name = p_parts[1].to_string();
                let threshold = p_parts[2]
                    .parse::<f32>()
                    .map_err(|e| format!("invalid threshold: {e}"))?;
                let bar_color = BossBarColor::parse(p_parts[3]);
                let bar_division = BossBarDivision::parse(p_parts[4]);

                phases.push(BossPhase {
                    phase_index,
                    name: phase_name,
                    health_threshold_percent: threshold,
                    bar_color,
                    bar_division,
                });
            }
            "loot" => {
                // format: item_id:min:max:chance
                // Note: item_id can be "minecraft:iron_ingot" which contains a colon!
                let last_colon = value.rfind(':').ok_or_else(|| format!("invalid loot format: {value}"))?;
                let chance_str = &value[last_colon + 1..];
                let rest1 = &value[..last_colon];

                let second_last_colon = rest1.rfind(':').ok_or_else(|| format!("invalid loot format: {value}"))?;
                let max_str = &rest1[second_last_colon + 1..];
                let rest2 = &rest1[..second_last_colon];

                let third_last_colon = rest2.rfind(':').ok_or_else(|| format!("invalid loot format: {value}"))?;
                let min_str = &rest2[third_last_colon + 1..];
                let item_id = rest2[..third_last_colon].to_string();

                let min_count = min_str
                    .parse::<u32>()
                    .map_err(|e| format!("invalid min_count: {e}"))?;
                let max_count = max_str
                    .parse::<u32>()
                    .map_err(|e| format!("invalid max_count: {e}"))?;
                let chance = chance_str
                    .parse::<f32>()
                    .map_err(|e| format!("invalid chance: {e}"))?;

                loot_drops.push(LootDrop {
                    item_id,
                    min_count,
                    max_count,
                    chance,
                });
            }
            _ => {}
        }
    }

    let id = id.ok_or_else(|| "missing id".to_string())?;
    let name = name.ok_or_else(|| "missing name".to_string())?;
    let base_entity = base_entity.unwrap_or_else(|| "zombie".to_string());
    let spawn_title = spawn_title.unwrap_or_else(|| name.clone());
    let max_health = max_health.unwrap_or(100.0);

    if phases.is_empty() {
        phases.push(BossPhase {
            phase_index: 1,
            name: "Phase 1".to_string(),
            health_threshold_percent: 1.0,
            bar_color: BossBarColor::Purple,
            bar_division: BossBarDivision::NoDivision,
        });
    }

    phases.sort_by(|a, b| {
        b.health_threshold_percent
            .partial_cmp(&a.health_threshold_percent)
            .unwrap()
    });

    let loot_table = LootTable {
        rolls,
        drops: loot_drops,
    };
    crate::loot::validate_loot_table_vanilla(&loot_table)?;

    Ok(BossDefinition {
        id,
        name,
        base_entity,
        spawn_title,
        max_health,
        phases,
        loot_table,
    })
}

#[derive(Default, Debug)]
pub struct BossStore {
    pub bosses: HashMap<String, BossDefinition>,
}

impl BossStore {
    pub fn new() -> Self {
        Self {
            bosses: HashMap::new(),
        }
    }

    pub fn register_boss(&mut self, def: BossDefinition) {
        self.bosses.insert(def.id.clone(), def);
    }

    pub fn load_bosses_dir(&mut self, dir: &Path) -> Result<usize, String> {
        if !dir.exists() {
            return Ok(0);
        }

        let entries = fs::read_dir(dir).map_err(|e| e.to_string())?;
        let mut count = 0;

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("boss") {
                let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
                let def = parse_boss_definition(&content)?;
                self.register_boss(def);
                count += 1;
            }
        }

        Ok(count)
    }

    pub fn spawn_boss(&self, id: &str, entity_id: u32) -> Result<BossInstance, String> {
        let def = self
            .bosses
            .get(id)
            .ok_or_else(|| format!("unknown boss: {id}"))?;
        Ok(BossInstance::new(def.clone(), entity_id))
    }
}
