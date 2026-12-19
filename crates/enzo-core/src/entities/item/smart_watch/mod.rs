//! Smart Watch: hands item that grants a punch level.

use crate::skills::EntityType;

use super::{
    ItemCategory, ItemConsumableEffect, ItemData, ItemKind, ItemPickup, ItemRequirements,
    ItemWorldPhysics,
};
use crate::entities::{AttributeSet, Equipment, EquipmentTags};

impl ItemData {
    pub const SMART_WATCH: Self = Self {
        kind: ItemKind::SmartWatch,
        category: ItemCategory::Hands,
        equipment: Equipment {
            tags: EquipmentTags::NONE,
            modifiers: AttributeSet::ZERO,
            // Jump, Dash, Fly, Melee, Mogging, EnzotellaShot, Shout
            skill_levels: [0, 0, 0, 1, 0, 0, 0],
        },
        requirements: ItemRequirements::new(&[EntityType::Playable], AttributeSet::ZERO),
        consumable_effect: ItemConsumableEffect::None,
        world_physics: ItemWorldPhysics::FALLING,
        pickup: ItemPickup::INTERACT,
        despawn_timer: 0.0,
    };
}

/// Visual/animation metadata co-located with the item module.
pub mod visual {
    pub const ID: &str = "smart_watch";
    pub const DISPLAY_NAME: &str = "Smart Watch";
    pub const VISUAL_SLOT: &str = "hands";
    pub const ICON: &str = "assets/items/smart_watch/icon.png";
    pub const WORLD_SPRITE: &str = "assets/items/smart_watch/world.png";
}

#[cfg(test)]
mod tests {
    use super::super::{ItemCategory, ItemKind};
    use crate::entities::EquipSlot;
    use crate::skills::{skill_level, SkillId};

    #[test]
    fn smart_watch_is_hands_item_that_grants_punch_level() {
        let item = ItemKind::SmartWatch.data();
        assert_eq!(item.kind, ItemKind::SmartWatch);
        assert_eq!(item.category, ItemCategory::Hands);
        assert_eq!(item.slot(), Some(EquipSlot::Hands));
        assert_eq!(skill_level(&item.equipment.skill_levels, SkillId::Melee), 1);
    }
}
