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
            name: "top_0",
            frame: Some(12),
        },
        BlockVisualState {
            name: "top_1",
            frame: Some(13),
        },
        BlockVisualState {
            name: "top_2",
            frame: Some(14),
        },
        BlockVisualState {
            name: "top_3",
            frame: Some(15),
        },
        BlockVisualState {
            name: "fill_0",
            frame: Some(16),
        },
        BlockVisualState {
            name: "fill_1",
            frame: Some(17),
        },
        BlockVisualState {
            name: "fill_2",
            frame: Some(18),
        },
        BlockVisualState {
            name: "fill_3",
            frame: Some(19),
        },
    ],
};
