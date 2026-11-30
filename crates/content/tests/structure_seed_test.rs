use std::path::PathBuf;
use talus_content::structure::{Structure, StructureBlock, load_structure};
use talus_contract::BlockPos;

fn generate_crypt(seed: u64) -> Structure {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/structures");
    load_structure(&directory, "crypt")
        .unwrap()
        .build(BlockPos { x: 0, y: 0, z: 0 }, seed)
        .unwrap()
}

#[test]
fn the_same_seed_generates_the_same_structure_twice() {
    for seed in [0, 42, u64::MAX] {
        assert_eq!(generate_crypt(seed), generate_crypt(seed), "{seed}");
    }
}

#[test]
fn a_different_seed_generates_a_different_structure() {
    assert_ne!(generate_crypt(42), generate_crypt(43));
}

#[test]
fn seed_42_output_stays_stable_across_releases() {
    let crypt = generate_crypt(42);
    let chests: Vec<_> = crypt
        .chests()
        .iter()
        .map(|chest| (chest.position.x, chest.position.z, chest.loot_seed))
        .collect();
    let mossy_blocks = crypt
        .blocks()
        .filter(|(_, block)| *block == StructureBlock::MossyCobblestone)
        .count();

    assert_eq!(
        chests,
        [(1, 6, 952668285404173263), (1, 3, 2498225835911956618)]
    );
    assert_eq!(mossy_blocks, 67);
}
