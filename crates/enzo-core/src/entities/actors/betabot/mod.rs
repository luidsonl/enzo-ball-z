//! Betabot enemies: small robots with simple variant-specific AIs.

use crate::ai::{Ai, BetabotKind};
use crate::math::Vec2;
use crate::mechanics::Locomotion;
use crate::skills::{SkillId, Skills};

use super::enemy::{EnemyData, EnemySpecies};
use crate::entities::base::attributes::{Attributes, Stats};
use crate::entities::base::components::{Health, TeamId};
use crate::entities::base::controller::Controller;
use crate::entities::base::entity::EntityKind;
use crate::entities::base::equipment::{EquipSlot, Equipment};
use crate::entities::item::{ItemData, ItemKind};
use crate::entities::spec::EntitySpec;

pub const BETABOT_SIZE: Vec2 = Vec2::new(24.0, 28.0);
pub const BETABOT_FLYER_SIZE: Vec2 = Vec2::new(24.0, 26.0);

pub const BETABOT_XP_REWARD: f32 = 20.0;
pub const BETABOT_CONTACT_DAMAGE: f32 = 3.0;

/// Sound contract (data IDs only; playback is client-side).
pub mod sound {
    pub const HURT: &str = "hit";
    pub const DEATH: &str = "death";
}

pub mod visual {
    pub const CELL: f32 = 32.0;
    pub const SHEET_JUMPER: &str = "assets/entities/betabot_jumper/sheet.png";
    pub const SHEET_PUNCHER: &str = "assets/entities/betabot_puncher/sheet.png";
    pub const SHEET_FLYER: &str = "assets/entities/betabot_flyer/sheet.png";
    pub const SHEET_ENZOTELLA: &str = "assets/entities/betabot_enzotella/sheet.png";
    pub const SHEET_MOGGER: &str = "assets/entities/betabot_mogger/sheet.png";
    pub const SHEET_SCREAMER: &str = "assets/entities/betabot_screamer/sheet.png";
}

impl Stats {
    pub fn betabot_ground() -> Self {
        Self {
            walk_speed: 70.0,
            run_speed: 70.0,
            jump_speed: 420.0,
            strength: 1.0,
            max_health: 3.0,
            max_aura: 100.0,
        }
    }

    pub fn betabot_flyer() -> Self {
        Self {
            walk_speed: 80.0,
            run_speed: 80.0,
            jump_speed: 0.0,
            strength: 1.0,
            max_health: 3.0,
            max_aura: 100.0,
        }
    }
}

impl EntitySpec {
    fn betabot_base(
        pos: Vec2,
        species: EnemySpecies,
        kind: BetabotKind,
        size: Vec2,
        stats: Stats,
        drop: Option<ItemKind>,
    ) -> Self {
        Self {
            kind: EntityKind::Enemy(EnemyData {
                species,
                xp_reward: BETABOT_XP_REWARD,
                contact_damage: BETABOT_CONTACT_DAMAGE,
                vulnerable_to_jump_damage: true,
                xp_awarded: false,
                death_timer: 0.0,
                drop,
                drop_awarded: false,
                attack_flash: 0.0,
            }),
            controller: Controller::from_ai(Ai::betabot(kind, pos)),
            team: TeamId::ENEMIES,
            pos,
            size,
            health: Health::full(stats.max_health),
            stats,
            attributes: Attributes::ZERO,
            equipment: Equipment::NONE,
            equipped: [None; EquipSlot::COUNT],
            locomotion: Locomotion::enemy(),
            skills: Skills::enemy(),
            impact: crate::mechanics::ImpactState::NONE,
            velocity: Vec2::ZERO,
            visual_character: None,
            visual_profile: Default::default(),
        }
    }

    pub fn betabot_jumper(pos: Vec2) -> Self {
        Self::betabot_base(
            pos,
            EnemySpecies::BetabotJumper,
            BetabotKind::Jumper,
            BETABOT_SIZE,
            Stats::betabot_ground(),
            Some(ItemKind::Sneakers67),
        )
    }

    pub fn betabot_puncher(pos: Vec2) -> Self {
        let mut spec = Self::betabot_base(
            pos,
            EnemySpecies::BetabotPuncher,
            BetabotKind::Puncher,
            BETABOT_SIZE,
            Stats::betabot_ground(),
            Some(ItemKind::SmartWatch),
        );
        // 3 + floor(strength/2) = 5 punch damage
        spec.stats.strength = 4.0;
        if let EntityKind::Enemy(data) = &mut spec.kind {
            data.contact_damage = 5.0;
        }
        let _ = spec
            .skills
            .loadout
            .assign(crate::input::ActionSlot::Slot1, SkillId::Melee);
        spec
    }

    pub fn betabot_flyer(pos: Vec2) -> Self {
        let mut spec = Self::betabot_base(
            pos,
            EnemySpecies::BetabotFlyer,
            BetabotKind::Flyer,
            BETABOT_FLYER_SIZE,
            Stats::betabot_flyer(),
            Some(ItemKind::FlyingCape),
        );
        let _ = spec
            .skills
            .loadout
            .assign(crate::input::ActionSlot::Slot1, SkillId::Fly);
        spec.skills.fly.active = true;
        spec.skills.fly.horizontal_intent = 0;
        spec.skills.fly.vertical_intent = 0;
        // Equip cape for visual/gameplay marker (bypass playable-only item validation).
        let cape = ItemData::FLYING_CAPE;
        if let Some(slot) = cape.slot() {
            spec.equipped[slot.index()] = Some(crate::entities::EquippedItem {
                slot,
                kind: cape.kind,
                equipment: cape.equipment,
            });
            spec.equipment = crate::entities::Equipment::from_equipped(&spec.equipped);
        }
        spec.equipment.skill_levels[SkillId::Fly.index()] = 1;
        spec
    }

    pub fn betabot_enzotella(pos: Vec2) -> Self {
        let mut spec = Self::betabot_base(
            pos,
            EnemySpecies::BetabotEnzotella,
            BetabotKind::Enzotella,
            BETABOT_SIZE,
            Stats::betabot_ground(),
            Some(ItemKind::EnzotellaGun),
        );
        let _ = spec
            .skills
            .loadout
            .assign(crate::input::ActionSlot::Slot1, SkillId::EnzotellaShot);
        let gun = ItemData::ENZOTELLA_GUN;
        if let Some(slot) = gun.slot() {
            spec.equipped[slot.index()] = Some(crate::entities::EquippedItem {
                slot,
                kind: gun.kind,
                equipment: gun.equipment,
            });
            spec.equipment = crate::entities::Equipment::from_equipped(&spec.equipped);
        }
        spec
    }

    pub fn betabot_mogger(pos: Vec2) -> Self {
        let mut spec = Self::betabot_base(
            pos,
            EnemySpecies::BetabotMogger,
            BetabotKind::Mogger,
            BETABOT_SIZE,
            Stats::betabot_ground(),
            Some(ItemKind::MoggerGun),
        );
        let _ = spec
            .skills
            .loadout
            .assign(crate::input::ActionSlot::Slot1, SkillId::Mogging);
        let gun = ItemData::MOGGER_GUN;
        if let Some(slot) = gun.slot() {
            spec.equipped[slot.index()] = Some(crate::entities::EquippedItem {
                slot,
                kind: gun.kind,
                equipment: gun.equipment,
            });
            spec.equipment = crate::entities::Equipment::from_equipped(&spec.equipped);
        }
        spec
    }

    pub fn betabot_screamer(pos: Vec2) -> Self {
        let mut spec = Self::betabot_base(
            pos,
            EnemySpecies::BetabotScreamer,
            BetabotKind::Screamer,
            BETABOT_SIZE,
            Stats::betabot_ground(),
            Some(ItemKind::Headphone),
        );
        let _ = spec
            .skills
            .loadout
            .assign(crate::input::ActionSlot::Slot1, SkillId::Shout);
        let headphone = ItemData::HEADPHONE;
        if let Some(slot) = headphone.slot() {
            spec.equipped[slot.index()] = Some(crate::entities::EquippedItem {
                slot,
                kind: headphone.kind,
                equipment: headphone.equipment,
            });
            spec.equipment = crate::entities::Equipment::from_equipped(&spec.equipped);
        }
        spec.equipment.skill_levels[SkillId::Shout.index()] = 1;
        spec
    }
}
