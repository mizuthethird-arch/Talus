use std::collections::HashMap;
use std::path::PathBuf;
use talus_content::structure::{StructureBlock, load_structure};
use talus_contract::BlockPos;

#[test]
fn a_dungeon_builds_in_a_test_world() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/structures");
    let origin = BlockPos {
        x: 10,
        y: 60,
        z: -20,
    };
    let structure = load_structure(&directory, "crypt")
        .unwrap()
        .build(origin, 42)
        .unwrap();

    let mut world = HashMap::new();
    for (position, block) in structure.blocks() {
        world.insert((position.x, position.y, position.z), block);
    }

    assert_eq!(world.len(), 9 * 9 * 5);
    assert!(matches!(
        world[&(10, 60, -20)],
        StructureBlock::Cobblestone | StructureBlock::MossyCobblestone
    ));
    assert_eq!(world[&(14, 61, -16)], StructureBlock::Air);
    assert_eq!(world[&(14, 61, -12)], StructureBlock::Air);
    assert_eq!(world[&(14, 62, -12)], StructureBlock::Air);
    assert_ne!(world[&(14, 63, -12)], StructureBlock::Air);
}
