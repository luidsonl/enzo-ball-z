//! Mogger Gun: futuristic hands item that grants Mogging skill level.

use crate::skills::{EntityType, SkillId, NO_SKILL_LEVELS};

use super::{
    ItemCategory, ItemConsumableEffect, ItemData, ItemKind, ItemPickup, ItemRequirements,
    ItemWorldPhysics,
};
use crate::entities::{AttributeSet, Equipment, EquipmentTags};

const MOGGER_GUN_SKILL_LEVELS: crate::skills::SkillLevels = {
    let mut levels = NO_SKILL_LEVELS;
    // Mogger Gun grants Mogging level 1.
    levels[SkillId::Mogging.index()] = 1;
    levels
};

impl ItemData {
    pub const MOGGER_GUN: Self = Self {
        kind: ItemKind::MoggerGun,
        category: ItemCategory::Hands,
        equipment: Equipment {
            tags: EquipmentTags::MOGGER_GUN,
            modifiers: AttributeSet::ZERO,
            skill_levels: MOGGER_GUN_SKILL_LEVELS,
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
    pub const ICON: &str = "assets/items/mogger_gun/icon.png";
    pub const WORLD_SPRITE: &str = "assets/items/mogger_gun/world.png";
    pub const GRANTS_SKILL: &str = "mogging";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::EquipSlot;
    use crate::skills::{skill_level, SkillId};

    #[test]
    fn mogger_gun_is_hands_item_that_grants_mogging_level() {
        let item = ItemData::MOGGER_GUN;
        assert_eq!(item.category, ItemCategory::Hands);
        assert_eq!(item.slot(), Some(EquipSlot::Hands));
        assert!(item.equipment.tags.contains(EquipmentTags::MOGGER_GUN));
        assert_eq!(
            skill_level(&item.equipment.skill_levels, SkillId::Mogging),
            1
        );
    }
}
