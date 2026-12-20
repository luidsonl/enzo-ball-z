use super::{OverworldTileDef, OverworldTileId};

pub const DEF: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Street,
    name: "street",
    symbol: Some('r'),
    walkable: true,
};
