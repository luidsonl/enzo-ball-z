use crate::map::{BlockDef, BlockId, CollisionKind, RenderKind, SpecialKind};

pub const DEF: BlockDef = BlockDef {
    id: BlockId::Ladder,
    name: "ladder",
    symbol: Some('H'),
    width: 1,
    height: 1,
    collision: CollisionKind::Climbable,
    resistance: crate::map::Resistance::None,
    special: SpecialKind::Climb,
    render: RenderKind::Ladder,
};
