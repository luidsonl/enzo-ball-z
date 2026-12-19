//! Wine Cup: instant-use consumable that restores all aura.

use crate::math::Vec2;
use crate::skills::EntityType;

use super::{
    ItemCategory, ItemConsumableEffect, ItemData, ItemKind, ItemPickup, ItemRequirements,
    ItemWorldPhysics,
};
use crate::entities::{AttributeSet, Equipment};

impl ItemData {
    pub const WINE_CUP: Self = Self {
        kind: ItemKind::WineCup,
        category: ItemCategory::Consumable,
        equipment: Equipment::NONE,
        requirements: ItemRequirements::new(&[EntityType::Playable], AttributeSet::ZERO),
        consumable_effect: ItemConsumableEffect::RestoreAuraFractionOfMax(1.0),
        world_physics: ItemWorldPhysics::FLOATING.with_size(Vec2::new(24.0, 24.0)),
        pickup: ItemPickup::TOUCH,
        despawn_timer: 0.0,
    };
}

/// Visual/animation metadata co-located with the item module.
pub mod visual {
    pub const ICON: &str = "assets/items/wine_cup/icon.png";
    pub const WORLD_SPRITE: &str = "assets/items/wine_cup/world.png";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::EquipSlot;

    #[test]
    fn wine_cup_restores_all_aura_and_has_medium_size() {
        let item = ItemData::WINE_CUP;
        assert_eq!(item.category, ItemCategory::Consumable);
        assert_eq!(item.slot(), None);
        assert_eq!(item.world_physics.collision_size, Vec2::new(24.0, 24.0));
        assert_eq!(
            item.consumable_effect,
            ItemConsumableEffect::RestoreAuraFractionOfMax(1.0)
        );
        let _ = EquipSlot::Hands;
    }
}
