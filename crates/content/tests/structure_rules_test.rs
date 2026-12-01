use std::path::Path;
use talus_content::structure::{StructureBlock, load_structure, parse_structure_definition};
use talus_contract::BlockPos;

#[test]
fn palette_uses_vanilla_ids() {
    for block in [
        StructureBlock::Air,
        StructureBlock::Cobblestone,
        StructureBlock::MossyCobblestone,
    ] {
        assert!(talus_content::is_vanilla_item(block.id()));
    }
}

#[test]
fn accepts_the_size_limits() {
    for input in [
        "width = 5\ndepth = 5\nheight = 4",
        "width = 16\ndepth = 16\nheight = 8",
    ] {
        assert!(parse_structure_definition(input).is_ok(), "{input:?}");
    }
}

#[test]
fn rejects_invalid_definitions() {
    for input in [
        "",
        "garbage",
        "width = 5\ndepth = 5",
        "width = 4\ndepth = 5\nheight = 4",
        "width = 5\ndepth = 17\nheight = 4",
        "width = 5\ndepth = 5\nheight = 9",
        "width = x\ndepth = 5\nheight = 4",
        "width = 5\nwidth = 5\ndepth = 5\nheight = 4",
        "width = 5\ndepth = 5\nheight = 4\nextra = 1",
    ] {
        assert!(parse_structure_definition(input).is_err(), "{input:?}");
    }
}

#[test]
fn rejects_hostile_and_missing_ids() {
    let long_id = "a".repeat(65);
    for id in ["", "../crypt", "a/b", "Crypt", long_id.as_str(), "missing"] {
        assert!(load_structure(Path::new("."), id).is_err(), "{id:?}");
    }
}

#[test]
fn rejects_an_origin_that_overflows_on_any_axis() {
    let definition = parse_structure_definition("width = 5\ndepth = 5\nheight = 4").unwrap();
    for (x, y, z) in [(i32::MAX, 0, 0), (0, i32::MAX, 0), (0, 0, i32::MAX)] {
        assert!(definition.build(BlockPos { x, y, z }, 1).is_err());
    }
}
