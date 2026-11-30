use std::collections::HashSet;
use std::path::PathBuf;
use talus_content::structure::{
    Structure, StructureBlock, VANILLA_CHEST_LOOT_TABLES, load_structure,
    parse_structure_definition,
};
use talus_contract::BlockPos;

const ORIGIN: BlockPos = BlockPos { x: 0, y: 0, z: 0 };
const ROOM: &str = "width = 5\ndepth = 5\nheight = 4\n";

fn build(extra: &str, seed: u64) -> Structure {
    parse_structure_definition(&format!("{ROOM}{extra}"))
        .unwrap()
        .build(ORIGIN, seed)
        .unwrap()
}

#[test]
fn shipped_crypt_has_two_chests_with_a_vanilla_loot_table() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/structures");
    let definition = load_structure(&directory, "crypt").unwrap();
    let structure = definition.build(ORIGIN, 42).unwrap();
    assert_eq!(structure.chests().len(), 2);
    for chest in structure.chests() {
        assert_eq!(chest.loot_table, "minecraft:chests/simple_dungeon");
    }
}

#[test]
fn chests_stand_on_the_floor_along_walls_and_never_block_the_door() {
    for seed in 0..200 {
        let structure = build(
            "chests = 4\nloot_table = minecraft:chests/simple_dungeon",
            seed,
        );
        let mut positions = HashSet::new();
        for chest in structure.chests() {
            let BlockPos { x, y, z } = chest.position;
            assert_eq!(y, 1);
            assert!((1..=3).contains(&x) && (1..=3).contains(&z));
            assert!(x == 1 || x == 3 || z == 1 || z == 3);
            assert_ne!((x, z), (2, 3));
            assert!(positions.insert((x, z)));
            assert!(
                structure
                    .blocks()
                    .any(|(p, b)| p == chest.position && b == StructureBlock::Chest)
            );
        }
        assert_eq!(positions.len(), 4);
    }
}

#[test]
fn every_allowed_loot_table_ships_with_the_vanilla_data() {
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../pumpkin/assets/datapack/data/minecraft/loot_table");
    for table in VANILLA_CHEST_LOOT_TABLES {
        let name = table.strip_prefix("minecraft:").unwrap();
        assert!(assets.join(format!("{name}.json")).is_file(), "{table}");
    }
}

#[test]
fn a_room_without_chest_fields_has_no_chests() {
    assert!(build("", 1).chests().is_empty());
}

#[test]
fn rejects_invalid_chest_settings() {
    for extra in [
        "chests = 1",
        "loot_table = minecraft:chests/simple_dungeon",
        "chests = 0\nloot_table = minecraft:chests/simple_dungeon",
        "chests = 5\nloot_table = minecraft:chests/simple_dungeon",
        "chests = 1\nloot_table = minecraft:chests/unknown",
        "chests = 1\nloot_table = mod:chests/simple_dungeon",
    ] {
        let input = format!("{ROOM}{extra}");
        assert!(parse_structure_definition(&input).is_err(), "{extra:?}");
    }
}
