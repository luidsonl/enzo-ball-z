//! Overworld tile definitions.

pub mod dirt;
pub mod empty;
pub mod grass;
pub mod house;
pub mod mountain;
pub mod palm;
pub mod path;
pub mod rock;
pub mod sand;
pub mod stage;
pub mod stone;
pub mod street;
pub mod tree;
pub mod water;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum OverworldTileId {
    Empty = 0,
    Grass = 1,
    Dirt = 2,
    Water = 3,
    Stone = 4,
    Mountain = 5,
    Tree = 6,
    House = 7,
    Path = 8,
    Street = 9,
    Stage = 10,
    Sand = 11,
    Rock = 12,
    Palm = 13,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverworldTileDef {
    pub id: OverworldTileId,
    pub name: &'static str,
    pub symbol: Option<char>,
    pub walkable: bool,
}

pub const TILE_EMPTY: OverworldTileDef = empty::DEF;
pub const TILE_GRASS: OverworldTileDef = grass::DEF;
pub const TILE_DIRT: OverworldTileDef = dirt::DEF;
pub const TILE_WATER: OverworldTileDef = water::DEF;
pub const TILE_STONE: OverworldTileDef = stone::DEF;
pub const TILE_MOUNTAIN: OverworldTileDef = mountain::DEF;
pub const TILE_TREE: OverworldTileDef = tree::DEF;
pub const TILE_HOUSE: OverworldTileDef = house::DEF;
pub const TILE_PATH: OverworldTileDef = path::DEF;
pub const TILE_STREET: OverworldTileDef = street::DEF;
pub const TILE_STAGE: OverworldTileDef = stage::DEF;
pub const TILE_SAND: OverworldTileDef = sand::DEF;
pub const TILE_ROCK: OverworldTileDef = rock::DEF;
pub const TILE_PALM: OverworldTileDef = palm::DEF;

pub const TILE_DEFS: &[OverworldTileDef] = &[
    TILE_EMPTY,
    TILE_GRASS,
    TILE_DIRT,
    TILE_WATER,
    TILE_STONE,
    TILE_MOUNTAIN,
    TILE_TREE,
    TILE_HOUSE,
    TILE_PATH,
    TILE_STREET,
    TILE_STAGE,
    TILE_SAND,
    TILE_ROCK,
    TILE_PALM,
];

pub fn def_by_id(id: OverworldTileId) -> &'static OverworldTileDef {
    TILE_DEFS.iter().find(|d| d.id == id).unwrap_or(&TILE_EMPTY)
}

pub fn def_by_name(name: &str) -> Option<&'static OverworldTileDef> {
    let name = name.trim().to_ascii_lowercase();
    match name.as_str() {
        "coconut_tree" | "coconut" | "palmtree" => return Some(&TILE_PALM),
        _ => {}
    }
    TILE_DEFS.iter().find(|d| d.name == name)
}

pub fn def_by_symbol(symbol: char) -> Option<&'static OverworldTileDef> {
    TILE_DEFS.iter().find(|d| d.symbol == Some(symbol))
}
