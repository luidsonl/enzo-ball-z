use super::{OverworldTileDef, OverworldTileId};

pub const DEF: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::House,
    name: "house",
    symbol: Some('h'),
    walkable: false,
};
