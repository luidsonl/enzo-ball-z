use super::{OverworldTileDef, OverworldTileId};

pub const DEF: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Path,
    name: "path",
    symbol: Some('p'),
    walkable: true,
};
