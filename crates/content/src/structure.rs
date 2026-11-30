use std::collections::BTreeMap;
use std::fs;
use std::ops::RangeInclusive;
use std::path::Path;

use talus_contract::BlockPos;

const SIDE_RANGE: RangeInclusive<i32> = 5..=16;
const HEIGHT_RANGE: RangeInclusive<i32> = 4..=8;
const MOSSY_ONE_IN: u64 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureBlock {
    Air,
    Cobblestone,
    MossyCobblestone,
}

impl StructureBlock {
    pub fn id(self) -> &'static str {
        match self {
            Self::Air => "minecraft:air",
            Self::Cobblestone => "minecraft:cobblestone",
            Self::MossyCobblestone => "minecraft:mossy_cobblestone",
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
        if self.next() % MOSSY_ONE_IN == 0 {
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
}

impl Structure {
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
        };
        structure.fill((0, 0, 0), (last_x, last_y, last_z), || random.stone());
        structure.fill((1, 1, 1), (last_x - 1, last_y - 1, last_z - 1), || {
            StructureBlock::Air
        });
        let door_x = self.width / 2;
        structure.fill((door_x, 1, last_z), (door_x, 2, last_z), || {
            StructureBlock::Air
        });
        Ok(structure)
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
    let definition = StructureDefinition {
        width: take_size(&mut fields, "width", SIDE_RANGE)?,
        depth: take_size(&mut fields, "depth", SIDE_RANGE)?,
        height: take_size(&mut fields, "height", HEIGHT_RANGE)?,
    };
    if !fields.is_empty() {
        return Err("unknown structure field".to_string());
    }
    Ok(definition)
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
