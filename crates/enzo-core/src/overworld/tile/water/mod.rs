use super::{OverworldTileDef, OverworldTileId};

pub const DEF: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Water,
    name: "water",
    symbol: Some('w'),
    walkable: false,
};
