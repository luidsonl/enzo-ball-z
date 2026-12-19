//! Overworld map, stage metadata, unlock state, and pathing.

pub mod map;
pub mod save;
pub mod state;
pub mod tile;

pub use map::{OverworldError, OverworldMap, OverworldMetadata, OverworldStageDef};
pub use save::{OverworldSaveData, OVERWORLD_SAVE_VERSION};
pub use state::{find_path, OverworldState};
pub use tile::{OverworldTileDef, OverworldTileId};

pub const WORLD_1: &str = include_str!("../../../../assets/overworld/world1.txt");
