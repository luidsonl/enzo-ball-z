use super::{OverworldTileDef, OverworldTileId};

pub const DEF: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Grass,
    name: "grass",
    symbol: Some('g'),
    walkable: false,
};
