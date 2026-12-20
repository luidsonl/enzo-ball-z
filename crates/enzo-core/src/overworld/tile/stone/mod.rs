use super::{OverworldTileDef, OverworldTileId};

pub const DEF: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Stone,
    name: "stone",
    symbol: Some('o'),
    walkable: false,
};
