//! IA componentizada.
//!
//! Cada entidade com IA carrega um componente [`Ai`] com o comportamento e o
//! estado daquele comportamento. O despachante [`update`] só traduz estado em
//! intenção (`locomotion.walk.intent_x`); física continua em `mechanics`/`physics`.
//!
//! Para adicionar um inimigo novo: crie `ai/<especie>.rs`, adicione uma variante
//! em [`AiBehavior`], um construtor em [`Ai`] e ligue no `EntitySpec`.

pub mod betabot;
pub mod slime;

pub use betabot::{BetabotAi, BetabotKind};
pub use slime::SlimeAi;

use crate::entities::{EntityId, EntityStore};
use crate::map::Level;
use crate::skills::SkillId;

/// Comportamentos conhecidos. Cada variante carrega o estado do comportamento,
/// então dois inimigos da mesma espécie não compartilham memória.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AiBehavior {
    Slime(SlimeAi),
    Betabot(BetabotAi),
}

impl AiBehavior {
    /// Direção de patrulha para o snapshot. Comportamentos sem patrulha usam 0.
    pub fn patrol_dir(self) -> i8 {
        match self {
            Self::Slime(state) => state.patrol_dir,
            Self::Betabot(state) => state.patrol_dir,
        }
    }
}

/// Componente de IA anexado a entidades não-jogáveis.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Ai {
    pub behavior: AiBehavior,
    pub enabled: bool,
    /// One-tick jump request consumed by world movement/physics step.
    pub wants_jump: bool,
    /// One-tick skill request consumed by world skill resolution.
    pub wants_skill: Option<SkillId>,
}

impl Ai {
    pub const fn new(behavior: AiBehavior) -> Self {
        Self {
            behavior,
            enabled: true,
            wants_jump: false,
            wants_skill: None,
        }
    }

    pub fn slime() -> Self {
        Self::new(AiBehavior::Slime(SlimeAi::default()))
    }

    pub fn slime_with_dir(patrol_dir: i8) -> Self {
        Self::new(AiBehavior::Slime(SlimeAi::new(patrol_dir)))
    }

    pub fn betabot(kind: BetabotKind, home: crate::math::Vec2) -> Self {
        Self::new(AiBehavior::Betabot(BetabotAi::new(kind, home)))
    }

    pub fn patrol_dir(self) -> i8 {
        self.behavior.patrol_dir()
    }
}

/// Avança a IA de todas as entidades que possuem o componente.
pub fn update(store: &mut EntityStore, level: &Level) {
    let ids: Vec<EntityId> = store
        .iter()
        .filter(|entity| entity.controller.is_ai())
        .map(|entity| entity.id)
        .collect();

    // Player target (MVP: player 0 center).
    let player_center = store.player(0).map(|p| p.body.center());

    for id in ids {
        let Some(entity) = store.get_mut(id) else {
            continue;
        };
        let Some(mut ai) = entity.ai().copied() else {
            continue;
        };

        ai.wants_jump = false;
        ai.wants_skill = None;

        if !ai.enabled || !entity.health.is_alive() {
            entity.locomotion.walk.intent_x = 0;
            if let Some(slot) = entity.ai_mut() {
                *slot = ai;
            }
            continue;
        }

        if let Some(pc) = player_center {
            let my = entity.body.center();
            let dx = (my.x - pc.x).abs();
            if dx > 900.0 {
                entity.locomotion.walk.intent_x = 0;
                entity.locomotion.vertical_intent = 0;
                entity.body.vel.x = 0.0;
                ai.wants_jump = false;
                ai.wants_skill = None;
                if let Some(slot) = entity.ai_mut() {
                    *slot = ai;
                }
                continue;
            }
        }

        ai.behavior = match ai.behavior {
            AiBehavior::Slime(state) => AiBehavior::Slime(slime::update(entity, level, state)),
            AiBehavior::Betabot(state) => AiBehavior::Betabot(betabot::update(
                entity,
                level,
                state,
                player_center,
                &mut ai,
            )),
        };
        if let Some(slot) = entity.ai_mut() {
            *slot = ai;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::EntitySpec;
    use crate::math::Vec2;

    fn level(source: &str) -> Level {
        Level::parse(source).unwrap()
    }

    #[test]
    fn slime_behavior_is_attached_by_spec() {
        let spec = EntitySpec::slime(Vec2::ZERO);
        let ai = spec.controller.ai().copied().expect("slime deve ter IA");
        assert!(ai.enabled);
        assert_eq!(ai.behavior, AiBehavior::Slime(SlimeAi::new(-1)));
    }

    #[test]
    fn disabled_ai_stops_intent() {
        let level = level("P...\n####\n");
        let mut store = EntityStore::new();
        let enemy = store.spawn(EntitySpec::slime(Vec2::new(32.0, 6.0)));
        {
            let entity = store.get_mut(enemy).unwrap();
            entity.locomotion.walk.intent_x = 1;
            if let Some(ai) = entity.ai_mut() {
                ai.enabled = false;
            }
        }

        update(&mut store, &level);

        assert_eq!(store.get(enemy).unwrap().locomotion.walk.intent_x, 0);
    }
}
