use super::{OverworldTileDef, OverworldTileId};

pub const DEF: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Empty,
    name: "empty",
    symbol: Some('.'),
    walkable: false,
};
