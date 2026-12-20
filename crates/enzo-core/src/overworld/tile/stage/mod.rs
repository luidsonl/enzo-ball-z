use super::{OverworldTileDef, OverworldTileId};

pub const DEF: OverworldTileDef = OverworldTileDef {
    id: OverworldTileId::Stage,
    name: "stage",
    symbol: Some('s'),
    walkable: true,
};
