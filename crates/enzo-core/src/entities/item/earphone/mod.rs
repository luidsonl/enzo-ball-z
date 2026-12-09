//! Earphone: base headgear that grants screaming power.

use crate::skills::EntityType;

use super::{
    ItemCategory, ItemConsumableEffect, ItemData, ItemKind, ItemPickup, ItemRequirements,
    ItemWorldPhysics,
};
use crate::entities::{AttributeId, AttributeSet, Equipment, EquipmentTags};

impl ItemData {
    pub const EARPHONE: Self = Self {
        kind: ItemKind::Earphone,
        category: ItemCategory::Headgear,
        equipment: Equipment {
            tags: EquipmentTags::NONE,
            modifiers: AttributeSet::ZERO.with(AttributeId::SCREAMING, 1),
            // Jump, Dash, Fly, Melee, Mogging, NutellaShot, Shout
            skill_levels: [0, 0, 0, 0, 0, 0, 1],
        },
        requirements: ItemRequirements::new(&[EntityType::Playable], AttributeSet::ZERO),
        consumable_effect: ItemConsumableEffect::None,
        world_physics: ItemWorldPhysics::FALLING,
        pickup: ItemPickup::INTERACT,
    };
}

/// Visual/animation metadata co-located with the item module.
pub mod visual {
    pub const ID: &str = "earphone";
    pub const DISPLAY_NAME: &str = "Earphone";
    pub const VISUAL_SLOT: &str = "head";
    pub const HIDES_HAIR: bool = false;
    pub const ICON: &str = "assets/items/earphone/icon.png";
    pub const WORLD_SPRITE: &str = "assets/items/earphone/world.png";
    pub const EQUIPPED_SPRITE: &str = "assets/items/earphone/equipped.png";
}

#[cfg(test)]
mod tests {
    use super::super::{ItemCategory, ItemKind};
    use crate::entities::{AttributeId, EquipSlot};
    use crate::skills::{skill_level, SkillId};

    #[test]
    fn earphone_is_headgear_that_grants_screaming() {
        let item = ItemKind::Earphone.data();
        assert_eq!(item.kind, ItemKind::Earphone);
        assert_eq!(item.category, ItemCategory::Headgear);
        assert_eq!(item.slot(), Some(EquipSlot::Head));
        assert_eq!(item.equipment.modifiers.get(AttributeId::SCREAMING), 1);
        assert_eq!(skill_level(&item.equipment.skill_levels, SkillId::Shout), 1);
    }
}
