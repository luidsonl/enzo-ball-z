//! Overworld tile definitions.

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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverworldTileDef {
    pub id: OverworldTileId,
    pub name: &'static str,
    pub symbol: Option<char>,
    pub walkable: bool,
}

pub const TILE_EMPTY: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Empty,
    name: "empty",
    symbol: Some('.'),
    walkable: false,
};
pub const TILE_GRASS: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Grass,
    name: "grass",
    symbol: Some('g'),
    walkable: false,
};
pub const TILE_DIRT: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Dirt,
    name: "dirt",
    symbol: Some('d'),
    walkable: false,
};
pub const TILE_WATER: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Water,
    name: "water",
    symbol: Some('w'),
    walkable: false,
};
pub const TILE_STONE: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Stone,
    name: "stone",
    symbol: Some('o'),
    walkable: false,
};
pub const TILE_MOUNTAIN: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Mountain,
    name: "mountain",
    symbol: Some('m'),
    walkable: false,
};
pub const TILE_TREE: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Tree,
    name: "tree",
    symbol: Some('t'),
    walkable: false,
};
pub const TILE_HOUSE: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::House,
    name: "house",
    symbol: Some('h'),
    walkable: false,
};
pub const TILE_PATH: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Path,
    name: "path",
    symbol: Some('p'),
    walkable: true,
};
pub const TILE_STREET: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Street,
    name: "street",
    symbol: Some('r'),
    walkable: true,
};
pub const TILE_STAGE: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Stage,
    name: "stage",
    symbol: Some('s'),
    walkable: true,
};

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
];

pub fn def_by_id(id: OverworldTileId) -> &'static OverworldTileDef {
    TILE_DEFS.iter().find(|d| d.id == id).unwrap_or(&TILE_EMPTY)
}

pub fn def_by_name(name: &str) -> Option<&'static OverworldTileDef> {
    let name = name.trim().to_ascii_lowercase();
    TILE_DEFS.iter().find(|d| d.name == name)
}

pub fn def_by_symbol(symbol: char) -> Option<&'static OverworldTileDef> {
    TILE_DEFS.iter().find(|d| d.symbol == Some(symbol))
}
