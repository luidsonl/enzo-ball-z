use crate::map::block::{BlockDef, BlockId, CollisionKind, RenderKind, Resistance, SpecialKind};
use crate::map::visual::{BlockVisual, BlockVisualState};

pub const DEF: BlockDef = BlockDef {
    id: BlockId::Water,
    name: "water",
    symbol: Some('~'),
    width: 1,
    height: 1,
    collision: CollisionKind::Fluid,
    resistance: Resistance::None,
    special: SpecialKind::Swim,
    render: RenderKind::Water,
};

pub const VISUAL: BlockVisual = BlockVisual {
    sheet: "assets/blocks/tiles.png",
    states: &[
        BlockVisualState {
            name: "top",
            frame: Some(12),
        },
        BlockVisualState {
            name: "fill",
            frame: Some(13),
        },
    ],
};
