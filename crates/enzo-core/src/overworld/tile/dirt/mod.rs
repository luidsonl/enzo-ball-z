use super::{OverworldTileDef, OverworldTileId};

pub const DEF: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Dirt,
    name: "dirt",
    symbol: Some('d'),
    walkable: false,
};
