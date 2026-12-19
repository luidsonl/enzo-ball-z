//! Componente genérico de inimigos.
//!
//! Todo inimigo usa os mesmos componentes de [`crate::entities::Entity`]. A
//! espécie identifica o payload e escolhe o módulo concreto que fornece números
//! e construção (`slime.rs`, e futuros `goblin.rs`, `bat.rs` etc.).
//!
//! O comportamento de IA não fica aqui: ele é o componente
//! [`crate::ai::Ai`], com um módulo por comportamento.

use crate::entities::item::ItemKind;

/// Espécies conhecidas pelo core. Cada variante deve ter um módulo concreto em
/// `entities/` e um comportamento em `ai/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum EnemySpecies {
    Slime,
    GiantSlime,
    BetabotJumper,
    BetabotPuncher,
    BetabotFlyer,
    BetabotEnzotella,
    BetabotMogger,
    BetabotScreamer,
}

/// Estado comum a qualquer inimigo. A intenção de patrulha fica no componente
/// `Ai`; aqui fica só o que o combate e a progressão precisam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnemyData {
    pub species: EnemySpecies,
    pub xp_reward: f32,
    pub contact_damage: f32,
    /// Whether this enemy can be damaged by a falling player stomp (Mario-like).
    pub vulnerable_to_jump_damage: bool,
    /// Marca que o XP da morte já foi concedido. Torna `process_kills`
    /// idempotente mesmo antes do despawn.
    pub xp_awarded: bool,
    /// Remaining time for the dying/despawn animation after health reaches zero.
    /// While > 0, the entity stays in the world for rendering but is inactive.
    pub death_timer: f32,
    /// Optional item dropped once when the enemy dies.
    pub drop: Option<ItemKind>,
    /// Guards one-time drop spawning.
    pub drop_awarded: bool,
    /// Short visual timer for attack telegraph/state.
    pub attack_flash: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enemy_data_is_a_plain_component() {
        let data = EnemyData {
            species: EnemySpecies::Slime,
            xp_reward: 10.0,
            contact_damage: 5.0,
            vulnerable_to_jump_damage: true,
            xp_awarded: false,
            death_timer: 0.0,
            drop: None,
            drop_awarded: false,
            attack_flash: 0.0,
        };
        assert_eq!(data.species, EnemySpecies::Slime);
        assert_eq!(data.xp_reward, 10.0);
        assert!(!data.xp_awarded);
        assert_eq!(data.death_timer, 0.0);
    }
}
