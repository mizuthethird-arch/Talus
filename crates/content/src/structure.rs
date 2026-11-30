use std::collections::BTreeMap;
use std::fs;
use std::ops::RangeInclusive;
use std::path::Path;

use talus_contract::BlockPos;

const SIDE_RANGE: RangeInclusive<i32> = 5..=16;
const HEIGHT_RANGE: RangeInclusive<i32> = 4..=8;
const CHEST_RANGE: RangeInclusive<i32> = 1..=4;
const MOSSY_ONE_IN: u64 = 4;

pub const VANILLA_CHEST_LOOT_TABLES: [&str; 5] = [
    "minecraft:chests/abandoned_mineshaft",
    "minecraft:chests/desert_pyramid",
    "minecraft:chests/jungle_temple",
    "minecraft:chests/simple_dungeon",
    "minecraft:chests/stronghold_corridor",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureBlock {
    Air,
    Cobblestone,
    MossyCobblestone,
    Chest,
}

/** The host is expected to store the table and seed on the chest so vanilla rules fill it when first opened. */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LootChest {
    pub position: BlockPos,
    pub loot_table: &'static str,
    pub loot_seed: u64,
}

impl StructureBlock {
    pub fn id(self) -> &'static str {
        match self {
            Self::Air => "minecraft:air",
            Self::Cobblestone => "minecraft:cobblestone",
            Self::MossyCobblestone => "minecraft:mossy_cobblestone",
            Self::Chest => "minecraft:chest",
        }
    }
}

/** SplitMix64: repeatable for a given seed on every platform and release; not for secrets. */
struct SeededRandom(u64);

impl SeededRandom {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    fn stone(&mut self) -> StructureBlock {
        if self.next().is_multiple_of(MOSSY_ONE_IN) {
            StructureBlock::MossyCobblestone
        } else {
            StructureBlock::Cobblestone
        }
    }
}

type Offset = (i32, i32, i32);

#[derive(Debug, PartialEq, Eq)]
pub struct Structure {
    origin: BlockPos,
    blocks: BTreeMap<Offset, StructureBlock>,
    chests: Vec<LootChest>,
}

impl Structure {
    pub fn chests(&self) -> &[LootChest] {
        &self.chests
    }

    pub fn blocks(&self) -> impl Iterator<Item = (BlockPos, StructureBlock)> + '_ {
        self.blocks
            .iter()
            .map(|(offset, block)| (self.position(*offset), *block))
    }

    fn position(&self, (x, y, z): Offset) -> BlockPos {
        BlockPos {
            x: self.origin.x + x,
            y: self.origin.y + y,
            z: self.origin.z + z,
        }
    }

    /** Fills a box given by two inclusive corners, as offsets from the origin. */
    fn fill(&mut self, from: Offset, to: Offset, mut block: impl FnMut() -> StructureBlock) {
        for x in from.0..=to.0 {
            for y in from.1..=to.1 {
                for z in from.2..=to.2 {
                    self.blocks.insert((x, y, z), block());
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StructureDefinition {
    width: i32,
    depth: i32,
    height: i32,
    loot: Option<ChestSettings>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChestSettings {
    count: i32,
    loot_table: &'static str,
}

impl StructureDefinition {
    /** Builds a closed stone room with a two-high doorway in the middle of the high-z wall. */
    pub fn build(&self, origin: BlockPos, seed: u64) -> Result<Structure, String> {
        let (last_x, last_y, last_z) = (self.width - 1, self.height - 1, self.depth - 1);
        if origin.x.checked_add(last_x).is_none()
            || origin.y.checked_add(last_y).is_none()
            || origin.z.checked_add(last_z).is_none()
        {
            return Err("structure does not fit at this origin".to_string());
        }
        let mut random = SeededRandom(seed);
        let mut structure = Structure {
            origin,
            blocks: BTreeMap::new(),
            chests: Vec::new(),
        };
        structure.fill((0, 0, 0), (last_x, last_y, last_z), || random.stone());
        structure.fill((1, 1, 1), (last_x - 1, last_y - 1, last_z - 1), || {
            StructureBlock::Air
        });
        let door_x = self.width / 2;
        structure.fill((door_x, 1, last_z), (door_x, 2, last_z), || {
            StructureBlock::Air
        });
        if let Some(loot) = self.loot {
            self.place_chests(&mut structure, loot, &mut random);
        }
        Ok(structure)
    }

    fn place_chests(
        &self,
        structure: &mut Structure,
        loot: ChestSettings,
        random: &mut SeededRandom,
    ) {
        let mut spots = self.wall_spots();
        for _ in 0..loot.count {
            let index = (random.next() % spots.len() as u64) as usize;
            let offset = spots.remove(index);
            structure.blocks.insert(offset, StructureBlock::Chest);
            structure.chests.push(LootChest {
                position: structure.position(offset),
                loot_table: loot.loot_table,
                loot_seed: random.next(),
            });
        }
    }

    /** Floor cells touching a wall, except the one just inside the doorway. */
    fn wall_spots(&self) -> Vec<Offset> {
        let (last_x, last_z) = (self.width - 2, self.depth - 2);
        let doorstep = (self.width / 2, 1, last_z);
        (1..=last_x)
            .flat_map(|x| (1..=last_z).map(move |z| (x, 1, z)))
            .filter(|&(x, _, z)| x == 1 || x == last_x || z == 1 || z == last_z)
            .filter(|spot| *spot != doorstep)
            .collect()
    }
}

pub fn parse_structure_definition(input: &str) -> Result<StructureDefinition, String> {
    let mut fields = BTreeMap::new();
    for line in input.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| "expected key = value".to_string())?;
        if fields.insert(key.trim(), value.trim()).is_some() {
            return Err("duplicate structure field".to_string());
        }
    }
    let loot = take_chest_settings(&mut fields)?;
    let definition = StructureDefinition {
        loot,
        width: take_size(&mut fields, "width", SIDE_RANGE)?,
        depth: take_size(&mut fields, "depth", SIDE_RANGE)?,
        height: take_size(&mut fields, "height", HEIGHT_RANGE)?,
    };
    if !fields.is_empty() {
        return Err("unknown structure field".to_string());
    }
    Ok(definition)
}

fn take_chest_settings(fields: &mut BTreeMap<&str, &str>) -> Result<Option<ChestSettings>, String> {
    if !fields.contains_key("chests") && !fields.contains_key("loot_table") {
        return Ok(None);
    }
    let count = take_size(fields, "chests", CHEST_RANGE)?;
    let loot_table = fields
        .remove("loot_table")
        .and_then(|name| {
            VANILLA_CHEST_LOOT_TABLES
                .into_iter()
                .find(|table| *table == name)
        })
        .ok_or_else(|| "loot_table is missing or not an allowed chest table".to_string())?;
    Ok(Some(ChestSettings { count, loot_table }))
}

fn take_size(
    fields: &mut BTreeMap<&str, &str>,
    key: &str,
    range: RangeInclusive<i32>,
) -> Result<i32, String> {
    fields
        .remove(key)
        .and_then(|value| value.parse().ok())
        .filter(|size| range.contains(size))
        .ok_or_else(|| format!("{key} is missing or out of range"))
}

/** Reads `<id>.structure` only when asked; the id is restricted so it cannot leave the folder. */
pub fn load_structure(directory: &Path, id: &str) -> Result<StructureDefinition, String> {
    let is_allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-';
    if id.is_empty() || id.len() > 64 || !id.chars().all(is_allowed) {
        return Err("invalid structure id".to_string());
    }
    let input = fs::read_to_string(directory.join(format!("{id}.structure")))
        .map_err(|error| format!("failed to read structure '{id}': {error}"))?;
    parse_structure_definition(&input)
}
