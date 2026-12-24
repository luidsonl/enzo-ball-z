//! Orquestração do mundo e passo fixo.

use crate::ai;
use crate::aura;
use crate::entities::{
    actors::enzo::ENZO_CROUCH_SIZE,
    actors::valentina::{VALENTINA_CROUCH_SIZE, VALENTINA_SIZE},
    item::ItemPickupMode,
    EnemySpecies, EntityId, EntitySpec, EntityStore, EquipError, EquipSlot, ItemData, ItemKind,
    PlayableCharacter, PlayerId, VisualProfile, ENZO_SIZE, GIANT_SLIME_SIZE, SLIME_SIZE,
};
use crate::events::{GameEvent, SkillRejectReason, TickOutput};
use crate::input::{PlayerCommand, TickInput};
use crate::map::TILE_SIZE;
use crate::map::{BlockId, Level, LevelError};
use crate::math::Vec2;
use crate::mechanics::{self, Locomotion};
use crate::progression::{self, SaveData};
use crate::skills::{
    enzotella_shot, mogging, punch, shout, LoadoutChange, LoadoutError, LoadoutRequest,
    SkillActivation, SkillId, SkillResult, SkillTiming,
};
use crate::snapshot::WorldSnapshot;
use crate::DT;

pub use crate::state::GamePhase;

/// Tempo entre a morte e o respawn automático.
pub const RESPAWN_DELAY: f32 = 1.2;

/// Duração da animação/estado de morte de inimigos antes do despawn.
pub const ENEMY_DEATH_DELAY: f32 = 0.4;

/// Distância abaixo do mapa em que a queda vira morte.
pub const FALL_DEATH_MARGIN: f32 = 64.0;

pub struct World {
    level: Level,
    initial_level: Level,
    store: EntityStore,
    tick: u64,
    phase: GamePhase,
    phase_timer: f32,
    pending_events: Vec<GameEvent>,
    sandbox_mode: bool,
}

impl World {
    pub fn new(source: &str) -> Result<Self, LevelError> {
        Self::new_with_mode(source, false)
    }

    pub fn new_sandbox(source: &str) -> Result<Self, LevelError> {
        Self::new_with_mode(source, true)
    }

    fn new_with_mode(source: &str, sandbox_mode: bool) -> Result<Self, LevelError> {
        let level = Level::parse(source)?;
        let mut store = EntityStore::new();

        let spawn = level
            .spawn_points(ENZO_SIZE)
            .first()
            .copied()
            .unwrap_or(Vec2::ZERO);
        store.spawn(EntitySpec::player(0, spawn));
        for spawn in &level.enemy_spawns {
            let pos = enemy_anchor(spawn.tile, &spawn.kind);
            spawn_enemy(&mut store, &spawn.kind, pos);
        }
        for spawn in &level.item_spawns {
            spawn_map_item(&mut store, spawn.tile, &spawn.kind);
        }

        let initial_level = level.clone();
        Ok(Self {
            level,
            initial_level,
            store,
            tick: 0,
            phase: GamePhase::Playing,
            phase_timer: 0.0,
            pending_events: Vec::new(),
            sandbox_mode,
        })
    }

    pub fn is_sandbox(&self) -> bool {
        self.sandbox_mode
    }

    /// Sandbox/debug: replace the current level with a registered/embedded level.
    pub fn sandbox_load_level(&mut self, source: &str) -> Result<(), crate::map::LevelError> {
        if !self.sandbox_mode {
            return Err(crate::map::LevelError::Empty);
        }
        let src = crate::levels::level_by_source(source).ok_or(crate::map::LevelError::Empty)?;
        let level = crate::map::Level::parse(src)?;
        let spawn = level
            .spawn_points(ENZO_SIZE)
            .first()
            .copied()
            .unwrap_or(Vec2::ZERO);
        self.level = level.clone();
        self.initial_level = level;
        // Keep player, reset position and transient state.
        let player_ids: Vec<EntityId> = self.store.players().map(|e| e.id).collect();
        for id in player_ids {
            if let Some(entity) = self.store.get_mut(id) {
                let max_aura = entity.stats.max_aura;
                let max_health = entity.stats.max_health.max(1.0);
                entity.body.pos = spawn;
                entity.body.vel = Vec2::ZERO;
                entity.body.on_ground = false;
                entity.health.current = max_health;
                if let Some(player) = entity.player_mut() {
                    player.aura = max_aura;
                    player.respawn = spawn;
                }
                entity.locomotion = crate::mechanics::Locomotion::player();
                entity.skills.reset();
            }
        }
        // Remove non-player entities and respawn map entities.
        let removable: Vec<EntityId> = self
            .store
            .iter()
            .filter(|entity| entity.is_enemy() || entity.is_projectile() || entity.is_item())
            .map(|entity| entity.id)
            .collect();
        for id in removable {
            self.store.despawn(id);
        }
        for spawn in &self.level.enemy_spawns {
            let pos = enemy_anchor(spawn.tile, &spawn.kind);
            spawn_enemy(&mut self.store, &spawn.kind, pos);
        }
        for spawn in &self.level.item_spawns {
            spawn_map_item(&mut self.store, spawn.tile, &spawn.kind);
        }
        self.phase = GamePhase::Playing;
        self.phase_timer = 0.0;
        Ok(())
    }

    /// Clears all equipped items from a player (used on match exit/retry/loss).
    pub fn clear_player_equipment(&mut self, player_id: PlayerId) {
        let Some(entity) = self.store.player_mut(player_id) else {
            return;
        };
        for slot in crate::entities::EquipSlot::ALL {
            let _ = entity.unequip(slot);
        }
        let ctx = entity.skill_context();
        for slot in crate::input::ActionSlot::ALL {
            let Some(skill) = entity.skills.loadout.get(slot) else {
                continue;
            };
            let blocked = skill.availability(ctx).is_err()
                || (!skill.def().can_use_underwater && entity.locomotion.swimming);
            if blocked {
                entity.skills.loadout.clear(slot);
            }
        }
    }

    /// Removes blocked/unavailable skills from all player loadouts.
    pub fn sanitize_player_loadouts(&mut self) {
        let ids: Vec<_> = self.store.players().map(|e| e.id).collect();
        for id in ids {
            let Some(entity) = self.store.get_mut(id) else {
                continue;
            };
            let ctx = entity.skill_context();
            for slot in crate::input::ActionSlot::ALL {
                let Some(skill) = entity.skills.loadout.get(slot) else {
                    continue;
                };
                let blocked = skill.availability(ctx).is_err()
                    || (!skill.def().can_use_underwater && entity.locomotion.swimming);
                if blocked {
                    entity.skills.loadout.clear(slot);
                }
            }
        }
    }

    pub fn level(&self) -> &Level {
        &self.level
    }

    pub fn store(&self) -> &EntityStore {
        &self.store
    }

    pub fn store_mut(&mut self) -> &mut EntityStore {
        &mut self.store
    }

    pub fn phase(&self) -> GamePhase {
        self.phase
    }

    pub fn phase_timer(&self) -> f32 {
        self.phase_timer
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn spawn_item(&mut self, item: ItemData, pos: Vec2) -> EntityId {
        self.store.spawn(EntitySpec::item(item, pos))
    }

    pub fn equip(&mut self, player_id: PlayerId, item: &ItemData) -> Result<(), EquipError> {
        let entity_id = self
            .store
            .player_entity_id(player_id)
            .ok_or(EquipError::NotEquippable)?;
        let before_ctx = self
            .store
            .get(entity_id)
            .ok_or(EquipError::NotEquippable)?
            .skill_context();
        self.store.equip(entity_id, item)?;
        if let Some(entity) = self.store.get_mut(entity_id) {
            let after_ctx = entity.skill_context();
            let (unlocked, locked) = entity
                .skills
                .reconcile_after_equipment_change(before_ctx, after_ctx);
            if !unlocked.is_empty() || !locked.is_empty() {
                self.pending_events.push(GameEvent::ItemEquipped {
                    player: entity_id,
                    item: item.kind,
                    unlocked_skills: unlocked,
                    locked_skills: locked,
                });
            }
        }
        Ok(())
    }

    /// Unequips a slot and drops the item into the world (inventory removed).
    pub fn unequip_slot(&mut self, player_id: PlayerId, slot: EquipSlot) -> bool {
        let (entity_id, old, pos, _unlocked_skills, locked_skills) = {
            let Some(entity) = self.store.player_mut(player_id) else {
                return false;
            };
            let entity_id = entity.id;
            let before_ctx = entity.skill_context();
            let Some(old) = entity.unequip(slot) else {
                return false;
            };
            let after_ctx = entity.skill_context();
            let (unlocked, locked) = entity
                .skills
                .reconcile_after_equipment_change(before_ctx, after_ctx);
            (entity_id, old, entity.body.pos, unlocked, locked)
        };
        self.store.spawn(EntitySpec::item(old.kind.data(), pos));
        self.pending_events.push(GameEvent::ItemDropped {
            player: entity_id,
            item: old.kind,
            locked_skills,
        });
        self.pending_events.push(GameEvent::SaveRequested);
        true
    }

    /// Updates visual customization for a player (authoritative, persisted via save).
    pub fn set_visual_profile(&mut self, player_id: PlayerId, profile: VisualProfile) -> bool {
        let Some(entity) = self.store.player_mut(player_id) else {
            return false;
        };
        entity.visual_profile = profile;
        let Some(player) = entity.player_mut() else {
            return false;
        };
        player.visual_profile = profile;
        self.pending_events.push(GameEvent::SaveRequested);
        true
    }

    /// Updates which playable character a player controls. This updates identity/profile
    /// metadata; respawn/rebuild flows may be required by callers for full asset swaps.
    pub fn set_playable_character(
        &mut self,
        player_id: PlayerId,
        character: PlayableCharacter,
    ) -> bool {
        let Some(entity) = self.store.player_mut(player_id) else {
            return false;
        };
        entity.visual_character = Some(character);
        let Some(player) = entity.player_mut() else {
            return false;
        };
        player.character = character;
        self.pending_events.push(GameEvent::SaveRequested);
        true
    }

    pub fn save_data(&self) -> Option<SaveData> {
        self.store
            .player(0)
            .and_then(progression::SaveData::from_entity)
    }

    pub fn load_save(&mut self, save: &SaveData) -> bool {
        let Some(save) = save.migrate() else {
            return false;
        };
        self.store
            .player_mut(0)
            .is_some_and(|entity| save.apply_to(entity))
    }

    pub fn apply_loadout(
        &mut self,
        player_id: PlayerId,
        request: LoadoutRequest,
    ) -> Result<LoadoutChange, LoadoutError> {
        let Some(entity_id) = self.store.player_entity_id(player_id) else {
            return Err(LoadoutError::NoPlayer);
        };
        let Some(entity) = self.store.get_mut(entity_id) else {
            return Err(LoadoutError::NoPlayer);
        };
        if !entity.health.is_alive() {
            return Err(LoadoutError::NoPlayer);
        }
        let context = entity.skill_context();
        let change = match request {
            LoadoutRequest::Assign { slot, skill } => {
                if let Err(lock) = skill.availability(context) {
                    return Err(LoadoutError::Unavailable { skill, lock });
                }
                entity.skills.loadout.assign(slot, skill)
            }
            LoadoutRequest::Clear { slot } => match entity.skills.loadout.clear(slot) {
                Some(skill) => LoadoutChange::Cleared { slot, skill },
                None => return Err(LoadoutError::EmptySlot),
            },
        };
        self.pending_events.push(GameEvent::LoadoutChanged {
            player: entity_id,
            change,
        });
        self.pending_events.push(GameEvent::SaveRequested);
        Ok(change)
    }

    pub fn step(&mut self, input: TickInput) -> TickOutput {
        let mut events = std::mem::take(&mut self.pending_events);

        for index in 0..crate::MAX_PLAYERS {
            let Some(command) = input.command(index) else {
                continue;
            };
            let player_id = index as PlayerId;
            match self.phase {
                GamePhase::Playing => self.apply_playing_command(player_id, command, &mut events),
                GamePhase::LevelUp => self.apply_level_up_command(player_id, command, &mut events),
                GamePhase::Dead | GamePhase::Victory => {
                    if command.restart {
                        self.respawn(&mut events);
                    }
                }
            }
        }

        match self.phase {
            GamePhase::Playing => self.step_playing(&mut events),
            GamePhase::Dead | GamePhase::LevelUp | GamePhase::Victory => {}
        }

        self.clear_input_edges();
        self.tick = self.tick.wrapping_add(1);
        TickOutput::new(events)
    }

    fn apply_playing_command(
        &mut self,
        player_id: PlayerId,
        command: PlayerCommand,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(entity_id) = self.store.player_entity_id(player_id) else {
            return;
        };

        if let Some(attribute) = command.allocate {
            if let Some(entity) = self.store.get_mut(entity_id) {
                let _ = progression::allocate_point(entity, attribute, events);
            }
        }

        let Some(entity) = self.store.player_mut(player_id) else {
            return;
        };
        if !entity.health.is_alive() {
            return;
        }
        if let Some(controller) = entity.controller.player_controller_mut() {
            controller.apply(command);
        }
        entity.locomotion.apply_command(command);
        // intenção de slots pré-física será lida do controller/input no step.
    }

    fn apply_level_up_command(
        &mut self,
        player_id: PlayerId,
        command: PlayerCommand,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(entity_id) = self.store.player_entity_id(player_id) else {
            return;
        };

        if let Some(attribute) = command.allocate {
            if let Some(entity) = self.store.get_mut(entity_id) {
                let _ = progression::allocate_point(entity, attribute, events);
            }
        }
    }

    fn step_playing(&mut self, events: &mut Vec<GameEvent>) {
        // 1. SixSeven
        for entity in self.store.players_mut() {
            let max_aura = entity.stats.max_aura;
            let key = entity.locomotion.take_sixseven_request();
            if let Some(key) = key {
                let sixseven = &mut entity.locomotion.sixseven;
                if let Some(player) = entity.kind.player_mut() {
                    aura::apply_sixseven(player, sixseven, key, max_aura);
                }
            }
        }

        // 2-4. Intent pré-física + física
        let level = &self.level;
        let fall_limit = level.height_px() + FALL_DEATH_MARGIN;
        for entity in self.store.iter_mut() {
            if !entity.is_actor() || !entity.health.is_alive() {
                continue;
            }
            // Pré-física: intenção de walk já está no locomotion; skills leem controller.
            let command = entity
                .controller
                .player_controller()
                .map(|c| PlayerCommand {
                    move_x: c.input.move_x,
                    move_y: c.input.move_y,
                    slots: c.input.slots,
                    ..PlayerCommand::none()
                })
                .unwrap_or_else(PlayerCommand::none);
            let crouch_sizes = crouch_sizes_for(entity);
            if let Some((stand, crouch)) = crouch_sizes {
                apply_crouch_posture(entity, level, stand, crouch);
            }
            let fly_was_active = entity.skills.fly.active;
            let ai_fly = if entity.controller.is_ai() {
                Some((
                    entity.skills.fly.active,
                    entity.skills.fly.horizontal_intent,
                    entity.skills.fly.vertical_intent,
                ))
            } else {
                None
            };
            entity
                .skills
                .apply_intent(command, &entity.body, entity.skill_context());
            if let Some((active, h, v)) = ai_fly {
                if active {
                    entity.skills.fly.active = true;
                    entity.skills.fly.horizontal_intent = h;
                    entity.skills.fly.vertical_intent = v;
                }
            }
            if !fly_was_active && entity.skills.fly.active {
                let fly = crate::skills::SkillId::Fly;
                let can_fly = entity.skills.has(fly)
                    && fly.availability(entity.skill_context()).is_ok()
                    && entity.aura() > 0.0;
                if !can_fly {
                    let slot = entity
                        .skills
                        .loadout
                        .slot_of(fly)
                        .unwrap_or(crate::input::ActionSlot::Slot1);
                    entity.skills.fly.active = false;
                    entity.skills.fly.horizontal_intent = 0;
                    entity.skills.fly.vertical_intent = 0;
                    if entity.aura() <= 0.0 {
                        events.push(GameEvent::SkillRejected {
                            player: entity.id,
                            slot,
                            skill: fly,
                            reason: crate::events::SkillRejectReason::NoAura,
                        });
                    }
                }
            }
            let mut speed_factor = entity.locomotion.speed_factor();
            if entity.locomotion.crouching && (entity.body.on_ground || entity.locomotion.swimming)
            {
                speed_factor *= 0.5;
            }
            let mut locomotion = entity.locomotion;
            // Validate flying: requires hold/skill and drains aura while active.
            if entity.skills.fly.active {
                let fly = crate::skills::SkillId::Fly;
                let can_fly = entity.skills.has(fly)
                    && fly.availability(entity.skill_context()).is_ok()
                    && entity.aura() > 0.0;
                if !can_fly {
                    entity.skills.fly.active = false;
                    entity.skills.fly.horizontal_intent = 0;
                    entity.skills.fly.vertical_intent = 0;
                }
            }

            let skill_ctx = entity.skill_context();
            let dash_pending_before = entity.skills.dash.pending;
            let dash_was_active = entity.skills.dash.is_active();
            let mut aura = entity.aura();
            entity.skills.step_physics(
                &mut entity.body,
                &entity.stats,
                level,
                speed_factor,
                DT,
                &mut locomotion,
                skill_ctx,
                &mut aura,
            );
            if entity.skills.jump.just_activated {
                let jump = crate::skills::SkillId::Jump;
                let slot = entity
                    .skills
                    .loadout
                    .slot_of(jump)
                    .unwrap_or(crate::input::ActionSlot::Slot1);
                events.push(GameEvent::SkillActivated {
                    player: entity.id,
                    slot,
                    skill: jump,
                });
                entity.skills.jump.just_activated = false;
            }
            if entity.skills.dash.just_activated {
                let dash = crate::skills::SkillId::Dash;
                let slot = entity
                    .skills
                    .loadout
                    .slot_of(dash)
                    .unwrap_or(crate::input::ActionSlot::Slot1);
                events.push(GameEvent::SkillActivated {
                    player: entity.id,
                    slot,
                    skill: dash,
                });
                entity.skills.dash.just_activated = false;
            }
            if dash_pending_before
                && !dash_was_active
                && !entity.skills.dash.is_active()
                && !entity.skills.dash.just_activated
            {
                let dash = crate::skills::SkillId::Dash;
                let cost = dash.effective_aura_cost(entity.skill_context());
                if entity.skills.cooldown(dash) <= 0.0 && aura < cost {
                    if let Some(slot) = entity.skills.loadout.slot_of(dash) {
                        events.push(GameEvent::SkillRejected {
                            player: entity.id,
                            slot,
                            skill: dash,
                            reason: SkillRejectReason::NoAura,
                        });
                    }
                }
            }
            if let Some(player) = entity.player_mut() {
                player.aura = aura;
            };
            entity.locomotion = locomotion;

            if entity.skills.fly.active {
                let drain = crate::skills::fly::AURA_PER_SECOND * DT;
                if let Some(player) = entity.player_mut() {
                    if player.aura > 0.0 {
                        player.aura = (player.aura - drain).max(0.0);
                    } else {
                        entity.skills.fly.active = false;
                    }
                }
                if entity.aura() <= 0.0 {
                    entity.skills.fly.active = false;
                    entity.skills.fly.horizontal_intent = 0;
                    entity.skills.fly.vertical_intent = 0;
                }
            }

            if entity.is_actor() && entity.body.pos.y > fall_limit {
                // Falling below the map is lethal even in Sigma state.
                entity.health.current = 0.0;
            }
        }

        // 2b. World item physics (modular per item type)
        for entity in self.store.iter_mut() {
            if !entity.is_item() {
                continue;
            }
            let Some(physics_cfg) = entity.item().map(|item| item.world_physics()) else {
                continue;
            };
            if !physics_cfg.gravity && !physics_cfg.collides_level {
                continue;
            }
            if physics_cfg.gravity {
                crate::physics::apply_gravity(&mut entity.body, DT);
            }
            if physics_cfg.collides_level {
                crate::physics::integrate(&mut entity.body, level, DT);
            } else {
                entity.body.pos += entity.body.vel * DT;
                entity.body.on_ground = false;
            }
        }

        // Tick/despawn world items (falling out or timed despawn).
        let mut expired_items: Vec<EntityId> = Vec::new();
        for entity in self.store.iter_mut() {
            if !entity.is_item() {
                continue;
            }
            if entity.body.pos.y > fall_limit {
                expired_items.push(entity.id);
                continue;
            }
            if let Some(item) = entity.item_mut() {
                if item.despawn_timer > 0.0 {
                    item.despawn_timer = (item.despawn_timer - DT).max(0.0);
                    if item.despawn_timer <= 0.0 {
                        expired_items.push(entity.id);
                    }
                }
            }
        }
        for id in expired_items {
            self.store.despawn(id);
        }

        // 5. Skills pós-física
        for index in 0..crate::MAX_PLAYERS {
            let player_id = index as PlayerId;
            let Some(entity_id) = self.store.player_entity_id(player_id) else {
                continue;
            };
            self.activate_post_physics(entity_id, events);
        }

        // 6. Projectiles (may damage destructible blocks)
        mogging::update_projectiles(&mut self.store, &mut self.level, DT, events);

        // 7. AI
        ai::update(&mut self.store, &self.level);
        self.resolve_enemy_ai_actions(events);

        // 8. Colisões
        mechanics::combat::contact_damage(&mut self.store, events);
        mechanics::combat::tick_timers(&mut self.store, DT);

        // 9. Timers de skills
        for entity in self.store.iter_mut() {
            entity.skills.tick(DT);
            entity.locomotion.tick(DT);
            entity.locomotion.tick_air_time(entity.body.on_ground, DT);
        }

        // 9b. World item pickup/collection (modular per item type).
        self.collect_world_items(events);

        // Sigma state: aura recovers to 100% in 3 seconds while active.
        for entity in self.store.players_mut() {
            if !entity.health.is_alive() {
                continue;
            }
            let max_aura = entity.stats.max_aura;
            let Some(player) = entity.player_mut() else {
                continue;
            };
            if !player.sigma.is_active() {
                continue;
            }
            let recover = max_aura / 3.0 * DT;
            player.aura = (player.aura + recover).min(max_aura);
        }

        // 10. Progressão
        progression::process_kills(&mut self.store, events);

        // 11. Limpeza
        let mut dead_to_despawn = Vec::new();
        let mut split_spawns: Vec<Vec2> = Vec::new();
        let mut drop_spawns: Vec<(ItemKind, Vec2)> = Vec::new();
        for entity in self.store.enemies_mut() {
            if let Some(enemy) = entity.enemy_mut() {
                if enemy.attack_flash > 0.0 {
                    enemy.attack_flash = (enemy.attack_flash - DT).max(0.0);
                }
            }
        }
        for entity in self.store.enemies_mut() {
            if entity.health.is_alive() {
                continue;
            }
            let (species, timer_ready, drop, drop_awarded) = {
                let Some(enemy) = entity.enemy_mut() else {
                    continue;
                };
                if enemy.death_timer <= 0.0 {
                    enemy.death_timer = ENEMY_DEATH_DELAY;
                } else {
                    enemy.death_timer = (enemy.death_timer - DT).max(0.0);
                }
                (
                    enemy.species,
                    enemy.death_timer <= 0.0,
                    enemy.drop,
                    enemy.drop_awarded,
                )
            };
            if timer_ready {
                if species == EnemySpecies::GiantSlime {
                    let bottom = entity.body.bottom();
                    let cx = entity.body.center().x;
                    for ox in [-18.0_f32, 0.0, 18.0] {
                        split_spawns.push(Vec2::new(
                            cx + ox - SLIME_SIZE.x * 0.5,
                            bottom - SLIME_SIZE.y,
                        ));
                    }
                }
                if let Some(kind) = drop {
                    if !drop_awarded {
                        if let Some(enemy) = entity.enemy_mut() {
                            enemy.drop_awarded = true;
                        }
                        let size = kind.data().world_physics.collision_size;
                        let pos = Vec2::new(
                            entity.body.center().x - size.x * 0.5,
                            entity.body.bottom() - size.y,
                        );
                        drop_spawns.push((kind, pos));
                    }
                }
                dead_to_despawn.push(entity.id);
            }
        }
        for id in dead_to_despawn {
            self.store.despawn(id);
        }
        for pos in split_spawns {
            spawn_enemy(&mut self.store, "slime", pos);
        }
        for (kind, pos) in drop_spawns {
            let mut item = kind.data();
            item.despawn_timer = 15.0;
            self.store.spawn(EntitySpec::item(item, pos));
        }

        let dead_players: Vec<EntityId> = self
            .store
            .players()
            .filter(|entity| !entity.health.is_alive())
            .map(|entity| entity.id)
            .collect();
        if !dead_players.is_empty() {
            for player in &dead_players {
                events.push(GameEvent::PlayerDied { player: *player });
                self.apply_death_progression(*player, events);
            }
            if self.sandbox_mode {
                self.sandbox_handle_player_deaths(events);
                return;
            }
            self.phase = GamePhase::Dead;
            self.phase_timer = RESPAWN_DELAY;
            return;
        }

        if let Some(flag) = self.level.flag_rect() {
            let reached = self
                .store
                .players()
                .any(|entity| entity.health.is_alive() && entity.rect().overlaps(flag));
            if reached {
                let clear_xp = self.level.metadata.clear_xp as f32;
                if clear_xp > 0.0 {
                    let player_ids: Vec<EntityId> =
                        self.store.players().map(|entity| entity.id).collect();
                    for player_id in player_ids {
                        if let Some(entity) = self.store.get_mut(player_id) {
                            progression::grant_xp(entity, clear_xp, events);
                        }
                    }
                }
                if let Some(player) = self.store.players().next().map(|entity| entity.id) {
                    events.push(GameEvent::Victory { player });
                }
                events.push(GameEvent::SaveRequested);
                self.phase = GamePhase::Victory;
            }
        }
    }

    fn activate_post_physics(&mut self, entity_id: EntityId, events: &mut Vec<GameEvent>) {
        let Some(snapshot) = self.store.get(entity_id) else {
            return;
        };
        if !snapshot.health.is_alive() || !snapshot.is_player() {
            return;
        }
        let Some(controller) = snapshot.controller.player_controller().copied() else {
            return;
        };
        let context = snapshot.skill_context();
        let loadout = snapshot.skills.loadout;
        let cooldowns = snapshot.skills.cooldowns;
        let stats = snapshot.stats;
        let rect = snapshot.rect();
        let facing = snapshot.body.facing;
        let team = snapshot.team;
        let player_aura = snapshot.aura();

        for (slot, skill) in loadout.iter() {
            let def = skill.def();
            if def.timing != SkillTiming::PostPhysics {
                continue;
            }
            let input = controller.input.slots[slot.index()];
            let wants = crate::skills::should_activate(def.activation, input);
            if !wants {
                continue;
            }
            if let Err(lock) = skill.availability(context) {
                events.push(GameEvent::SkillRejected {
                    player: entity_id,
                    slot,
                    skill,
                    reason: SkillRejectReason::Unavailable(lock),
                });
                continue;
            }
            let aura_cost = skill.effective_aura_cost(context);
            let cooldown = skill.effective_cooldown(context);
            if cooldowns[skill.index()] > 0.0 {
                events.push(GameEvent::SkillRejected {
                    player: entity_id,
                    slot,
                    skill,
                    reason: SkillRejectReason::Cooldown,
                });
                continue;
            }
            if player_aura < aura_cost {
                events.push(GameEvent::SkillRejected {
                    player: entity_id,
                    slot,
                    skill,
                    reason: SkillRejectReason::NoAura,
                });
                continue;
            }
            if !def.can_use_underwater
                && self
                    .store
                    .get(entity_id)
                    .is_some_and(|e| e.locomotion.swimming)
            {
                events.push(GameEvent::SkillRejected {
                    player: entity_id,
                    slot,
                    skill,
                    reason: SkillRejectReason::Unavailable(
                        crate::skills::SkillLock::BlockedByState,
                    ),
                });
                continue;
            }

            let act = SkillActivation {
                entity_id,
                slot,
                input,
                move_x: controller.input.move_x,
                move_y: controller.input.move_y,
                rect,
                facing,
                aura: player_aura,
                stats: &stats,
                team,
                tick: self.tick,
            };

            let result = match skill {
                SkillId::Melee => {
                    let Some(entity) = self.store.get_mut(entity_id) else {
                        return;
                    };
                    let mut state = entity.skills.punch;
                    let r = punch::activate(&mut state, act, &mut self.store, events);
                    if let Some(entity) = self.store.get_mut(entity_id) {
                        entity.skills.punch = state;
                    }
                    r
                }
                SkillId::Mogging => {
                    let Some(entity) = self.store.get_mut(entity_id) else {
                        return;
                    };
                    let mut state = entity.skills.mogging;
                    let r = mogging::activate(&mut state, act, &mut self.store, events);
                    if let Some(entity) = self.store.get_mut(entity_id) {
                        entity.skills.mogging = state;
                    }
                    r
                }
                SkillId::EnzotellaShot => {
                    let Some(entity) = self.store.get_mut(entity_id) else {
                        return;
                    };
                    let mut state = entity.skills.enzotella_shot;
                    let r = enzotella_shot::activate(&mut state, act, &mut self.store, events);
                    if let Some(entity) = self.store.get_mut(entity_id) {
                        entity.skills.enzotella_shot = state;
                    }
                    r
                }
                SkillId::Shout => {
                    let Some(entity) = self.store.get_mut(entity_id) else {
                        return;
                    };
                    let mut state = entity.skills.shout;
                    let r = shout::activate(&mut state, act, &mut self.store, events);
                    if let Some(entity) = self.store.get_mut(entity_id) {
                        entity.skills.shout = state;
                    }
                    r
                }
                _ => SkillResult::Idle,
            };

            if matches!(result, SkillResult::Started) {
                if let Some(entity) = self.store.get_mut(entity_id) {
                    if let Some(player) = entity.player_mut() {
                        if aura_cost > 0.0 {
                            let _ = aura::spend(player, aura_cost);
                        }
                    }
                    if cooldown > 0.0 {
                        entity.skills.cooldowns[skill.index()] = cooldown + DT;
                    }
                }
            }
        }
    }

    fn resolve_enemy_ai_actions(&mut self, events: &mut Vec<GameEvent>) {
        let ids: Vec<EntityId> = self
            .store
            .iter()
            .filter(|e| e.is_enemy() && e.health.is_alive())
            .map(|e| e.id)
            .collect();

        for entity_id in ids {
            let (wants_jump, wants_skill, on_ground, jump_speed, stats, rect, facing, team) = {
                let Some(entity) = self.store.get(entity_id) else {
                    continue;
                };
                let Some(ai) = entity.ai().copied() else {
                    continue;
                };
                (
                    ai.wants_jump,
                    ai.wants_skill,
                    entity.body.on_ground,
                    entity.stats.jump_speed,
                    entity.stats,
                    entity.body.rect(),
                    entity.body.facing,
                    entity.team,
                )
            };

            if wants_jump && on_ground {
                if let Some(entity) = self.store.get_mut(entity_id) {
                    entity.body.vel.y = -jump_speed;
                    entity.body.on_ground = false;
                }
            }

            let Some(skill) = wants_skill else {
                continue;
            };
            // Enemies use direct skill activation (simple deterministic bot behavior).
            let cooldown = {
                let Some(entity) = self.store.get(entity_id) else {
                    continue;
                };
                entity.skills.cooldowns[skill.index()]
            };
            if cooldown > 0.0 {
                continue;
            }

            let aura = {
                let Some(entity) = self.store.get(entity_id) else {
                    continue;
                };
                entity.max_aura()
            };
            let context = {
                let Some(entity) = self.store.get(entity_id) else {
                    continue;
                };
                entity.skill_context()
            };
            if skill.availability(context).is_err() {
                continue;
            }

            let act = crate::skills::SkillActivation {
                entity_id,
                slot: crate::input::ActionSlot::Slot1,
                input: crate::input::SlotInput::pressed(),
                move_x: 0,
                move_y: 0,
                rect,
                facing,
                aura,
                stats: &stats,
                team,
                tick: self.tick,
            };

            let result = match skill {
                SkillId::Melee => {
                    let Some(entity) = self.store.get_mut(entity_id) else {
                        continue;
                    };
                    let mut state = entity.skills.punch;
                    let r = punch::activate(&mut state, act, &mut self.store, events);
                    if let Some(entity) = self.store.get_mut(entity_id) {
                        entity.skills.punch = state;
                    }
                    r
                }
                SkillId::Mogging => {
                    let Some(entity) = self.store.get_mut(entity_id) else {
                        continue;
                    };
                    let mut state = entity.skills.mogging;
                    let r = mogging::activate(&mut state, act, &mut self.store, events);
                    if let Some(entity) = self.store.get_mut(entity_id) {
                        entity.skills.mogging = state;
                    }
                    r
                }
                SkillId::EnzotellaShot => {
                    let Some(entity) = self.store.get_mut(entity_id) else {
                        continue;
                    };
                    let mut state = entity.skills.enzotella_shot;
                    let r = enzotella_shot::activate(&mut state, act, &mut self.store, events);
                    if let Some(entity) = self.store.get_mut(entity_id) {
                        entity.skills.enzotella_shot = state;
                    }
                    r
                }
                SkillId::Shout => {
                    let Some(entity) = self.store.get_mut(entity_id) else {
                        continue;
                    };
                    let mut state = entity.skills.shout;
                    let r = shout::activate(&mut state, act, &mut self.store, events);
                    if let Some(entity) = self.store.get_mut(entity_id) {
                        entity.skills.shout = state;
                    }
                    r
                }
                _ => crate::skills::SkillResult::Idle,
            };

            if matches!(result, crate::skills::SkillResult::Started) {
                let cooldown = skill.effective_cooldown(context);
                if let Some(entity) = self.store.get_mut(entity_id) {
                    if cooldown > 0.0 {
                        entity.skills.cooldowns[skill.index()] = cooldown + DT;
                    }
                    if let Some(enemy) = entity.enemy_mut() {
                        enemy.attack_flash = 0.25;
                    }
                }
            }
        }
    }

    fn collect_world_items(&mut self, events: &mut Vec<GameEvent>) {
        #[derive(Clone, Copy)]
        struct PickupDecision {
            player_eid: EntityId,
            item_eid: EntityId,
        }
        #[derive(Clone, Copy)]
        struct Candidate {
            item_eid: EntityId,
            mode: ItemPickupMode,
            priority: i32,
            dist2: i64,
        }

        let player_ids: Vec<EntityId> = self.store.players().map(|e| e.id).collect();
        let mut consumed_items: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
        let mut decisions: Vec<PickupDecision> = Vec::new();

        for player_eid in &player_ids {
            let Some(player) = self.store.get(*player_eid) else {
                continue;
            };
            if !player.health.is_alive() || player.player().is_none() {
                continue;
            }
            let interact_pressed = player
                .controller
                .player_controller()
                .is_some_and(|c| c.input.interact);
            let player_rect = player.rect();
            let pc = player_rect.center();

            let mut candidates: Vec<Candidate> = self
                .store
                .iter()
                .filter_map(|e| {
                    if !e.is_item() {
                        return None;
                    }
                    let item = e.item().copied()?;
                    let rect = e.rect();
                    if !player_rect.overlaps(rect) {
                        return None;
                    }
                    let ic = rect.center();
                    let dx = (ic.x - pc.x) as i64;
                    let dy = (ic.y - pc.y) as i64;
                    let pickup = item.pickup();
                    Some(Candidate {
                        item_eid: e.id,
                        mode: pickup.mode,
                        priority: pickup.priority,
                        dist2: dx * dx + dy * dy,
                    })
                })
                .collect();

            // Deterministic base order (priority for interact is applied below).
            candidates.sort_unstable_by_key(|c| (c.dist2, c.item_eid.0));

            // Touch/instant-use items: auto-collect on overlap.
            for c in &candidates {
                if consumed_items.contains(&c.item_eid.0) {
                    continue;
                }
                if !matches!(c.mode, ItemPickupMode::Touch) {
                    continue;
                }
                decisions.push(PickupDecision {
                    player_eid: *player_eid,
                    item_eid: c.item_eid,
                });
                consumed_items.insert(c.item_eid.0);
            }

            // Interact items: action button picks one by collision/pickup priority.
            if interact_pressed {
                let mut interact_candidates: Vec<Candidate> = candidates
                    .iter()
                    .copied()
                    .filter(|c| {
                        matches!(c.mode, ItemPickupMode::Interact)
                            && !consumed_items.contains(&c.item_eid.0)
                    })
                    .collect();
                interact_candidates.sort_unstable_by(|a, b| {
                    b.priority
                        .cmp(&a.priority)
                        .then_with(|| a.dist2.cmp(&b.dist2))
                        .then_with(|| a.item_eid.0.cmp(&b.item_eid.0))
                });
                if let Some(best) = interact_candidates.first() {
                    decisions.push(PickupDecision {
                        player_eid: *player_eid,
                        item_eid: best.item_eid,
                    });
                    consumed_items.insert(best.item_eid.0);
                }
            }
        }

        for decision in decisions {
            self.apply_item_pickup(decision.player_eid, decision.item_eid, events);
        }
    }

    fn apply_item_pickup(
        &mut self,
        player_eid: EntityId,
        item_eid: EntityId,
        _events: &mut Vec<GameEvent>,
    ) {
        let Some((item_data, drop_pos)) = self
            .store
            .get(item_eid)
            .and_then(|e| e.item().copied().map(|data| (data, e.body.pos)))
        else {
            return;
        };
        let Some(player_snapshot) = self.store.get(player_eid) else {
            return;
        };
        if !player_snapshot.health.is_alive() || player_snapshot.player().is_none() {
            return;
        }

        // General usability/requirements gate (entity type + character attributes).
        if item_data
            .requirements
            .allows(
                player_snapshot.entity_type(),
                player_snapshot.character_attribute_set(),
            )
            .is_err()
        {
            return;
        }

        if item_data.is_consumable() {
            // Instant-use consumable: apply effect and consume only if applicable.
            let applied = {
                let Some(player) = self.store.get_mut(player_eid) else {
                    return;
                };
                let hp = player.health.current;
                let max_hp = player.stats.max_health;
                let aura = player.aura();
                let max_aura = player.stats.max_aura;
                let heal = item_data.consumable_effect.resolve_heal(hp, max_hp);
                let aura_gain = item_data.consumable_effect.resolve_aura(aura, max_aura);
                if heal > 0.0 {
                    player.health.current = (hp + heal).min(max_hp);
                    true
                } else if aura_gain > 0.0 {
                    if let Some(p) = player.player_mut() {
                        p.aura = (aura + aura_gain).min(max_aura);
                    }
                    true
                } else {
                    item_data
                        .consumable_effect
                        .can_apply(hp, max_hp, aura, max_aura)
                }
            };
            if applied {
                self.store.despawn(item_eid);
                self.pending_events.push(GameEvent::ItemPicked {
                    player: player_eid,
                    item: item_data.kind,
                    unlocked_skills: Vec::new(),
                });
                self.pending_events.push(GameEvent::SaveRequested);
            }
            return;
        }

        // Equippables: place directly into the character slot.
        let Some(slot) = item_data.slot() else {
            return;
        };
        // Validate equipment-specific eligibility (same as direct equip).
        {
            let Some(player) = self.store.get(player_eid) else {
                return;
            };
            if item_data
                .can_be_equipped_by(player.entity_type(), player.character_attribute_set())
                .is_err()
            {
                return;
            }
        }

        let (drop_old, unlocked_skills, locked_skills) = {
            let Some(player) = self.store.get_mut(player_eid) else {
                return;
            };
            let before_ctx = player.skill_context();
            let old = player.unequip(slot);
            if player.try_equip(&item_data).is_err() {
                // Restore previous item if equip unexpectedly fails.
                if let Some(old_item) = old {
                    let _ = player.try_equip(&old_item.kind.data());
                }
                return;
            }
            let after_ctx = player.skill_context();
            let (unlocked, locked) = player
                .skills
                .reconcile_after_equipment_change(before_ctx, after_ctx);
            (old, unlocked, locked)
        };

        self.store.despawn(item_eid);
        if let Some(old_item) = drop_old {
            let drop_at = self
                .store
                .get(player_eid)
                .map(|p| p.body.pos)
                .unwrap_or(drop_pos);
            self.store
                .spawn(EntitySpec::item(old_item.kind.data(), drop_at));
            self.pending_events.push(GameEvent::ItemDropped {
                player: player_eid,
                item: old_item.kind,
                locked_skills: locked_skills.clone(),
            });
        }
        self.pending_events.push(GameEvent::ItemPicked {
            player: player_eid,
            item: item_data.kind,
            unlocked_skills,
        });
        self.pending_events.push(GameEvent::SaveRequested);
    }

    fn clear_input_edges(&mut self) {
        for entity in self.store.players_mut() {
            if let Some(controller) = entity.controller.player_controller_mut() {
                controller.clear_edges();
            }
        }
    }

    fn respawn(&mut self, events: &mut Vec<GameEvent>) {
        let spawn = self
            .level
            .spawn_points(ENZO_SIZE)
            .first()
            .copied()
            .unwrap_or(Vec2::ZERO);

        for entity in self.store.players_mut() {
            entity.body.pos = spawn;
            entity.body.vel = Vec2::ZERO;
            entity.body.on_ground = false;
            entity.health.current = entity.stats.max_health;
            entity.health.iframes = 0.0;
            let max_aura = entity.stats.max_aura;
            if let Some(player) = entity.player_mut() {
                player.aura = max_aura;
                player.respawn = spawn;
                player.pending_level_up = player.points > 0;
            }
            entity.locomotion = Locomotion::player();
            entity.skills.reset();
            // On match loss/retry, equipped items are lost and blocked skills removed.
            for slot in crate::entities::EquipSlot::ALL {
                let _ = entity.unequip(slot);
            }
            let _ = entity
                .skills
                .loadout
                .clear_unavailable(entity.skill_context());
            if let Some(controller) = entity.controller.player_controller_mut() {
                *controller = Default::default();
            }
        }

        let removable: Vec<EntityId> = self
            .store
            .iter()
            .filter(|entity| entity.is_enemy() || entity.is_projectile() || entity.is_item())
            .map(|entity| entity.id)
            .collect();
        for id in removable {
            self.store.despawn(id);
        }
        for spawn in &self.level.enemy_spawns {
            let pos = enemy_anchor(spawn.tile, &spawn.kind);
            spawn_enemy(&mut self.store, &spawn.kind, pos);
        }
        for spawn in &self.level.item_spawns {
            spawn_map_item(&mut self.store, spawn.tile, &spawn.kind);
        }

        self.phase = GamePhase::Playing;
        self.phase_timer = 0.0;
        events.push(GameEvent::PhaseRestarted { player: 0 });
    }

    fn apply_death_progression(&mut self, eid: EntityId, events: &mut Vec<GameEvent>) {
        let Some(entity) = self.store.get_mut(eid) else {
            return;
        };
        if entity.player().is_none() {
            return;
        }
        let mut rng =
            crate::rng::Rng::new(self.tick ^ (eid.0 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let _ = progression::apply_death_penalty(entity, &mut rng, events);
        let _ = entity
            .skills
            .loadout
            .clear_unavailable(entity.skill_context());
    }

    fn sandbox_handle_player_deaths(&mut self, _events: &mut Vec<GameEvent>) {
        let player_entity_ids: Vec<EntityId> = self.store.players().map(|e| e.id).collect();
        for eid in player_entity_ids {
            let dead_or_should_handle = self
                .store
                .get(eid)
                .is_some_and(|e| e.player().is_some() && !e.health.is_alive());
            if !dead_or_should_handle {
                continue;
            }
            // Progression penalty is applied on death detection; sandbox respawns immediately.
            self.sandbox_respawn_player(eid);
        }
        self.phase = GamePhase::Playing;
        self.phase_timer = 0.0;
    }

    fn sandbox_respawn_player(&mut self, eid: EntityId) {
        let spawn = self
            .level
            .spawn_points(ENZO_SIZE)
            .first()
            .copied()
            .unwrap_or(Vec2::ZERO);
        let Some(entity) = self.store.get_mut(eid) else {
            return;
        };
        if entity.player().is_none() {
            return;
        }
        entity.body.pos = spawn;
        entity.body.vel = Vec2::ZERO;
        entity.body.on_ground = false;
        entity.health.iframes = 0.0;
        let max_aura = entity.stats.max_aura;
        let max_health = entity.stats.max_health;
        entity.health.current = max_health.max(1.0);
        if let Some(player) = entity.player_mut() {
            player.aura = max_aura;
            player.respawn = spawn;
            player.pending_level_up = player.points > 0;
        }
        entity.locomotion = Locomotion::player();
        entity.skills.reset();
        // On match loss/retry, equipped items are lost and blocked skills removed.
        for slot in crate::entities::EquipSlot::ALL {
            let _ = entity.unequip(slot);
        }
        let _ = entity
            .skills
            .loadout
            .clear_unavailable(entity.skill_context());
        if let Some(controller) = entity.controller.player_controller_mut() {
            *controller = Default::default();
        }
    }

    // --- Sandbox/debug APIs (authoritative core mutations) ---

    pub fn sandbox_set_sigma_mode(&mut self, player_id: PlayerId, enabled: bool) -> bool {
        if !self.sandbox_mode {
            return false;
        }
        let Some(entity) = self.store.player_mut(player_id) else {
            return false;
        };
        let max_health = entity.stats.max_health;
        {
            let Some(player) = entity.player_mut() else {
                return false;
            };
            player.sigma.set_active(enabled);
        }
        if enabled {
            // Keep player healthy when entering Sigma state; aura recovers over time while active.
            entity.health.current = entity.health.current.max(max_health);
        }
        true
    }

    pub fn sandbox_debug_set_level(&mut self, player_id: PlayerId, level: u32) -> bool {
        if !self.sandbox_mode {
            return false;
        }
        let Some(entity) = self.store.player_mut(player_id) else {
            return false;
        };
        progression::debug_set_level(entity, level)
    }

    pub fn sandbox_debug_grant_levels(&mut self, player_id: PlayerId, levels: u32) -> bool {
        if !self.sandbox_mode {
            return false;
        }
        let Some(entity) = self.store.player_mut(player_id) else {
            return false;
        };
        progression::debug_grant_levels(entity, levels)
    }

    pub fn sandbox_debug_reset_attributes(&mut self, player_id: PlayerId) -> bool {
        if !self.sandbox_mode {
            return false;
        }
        let Some(entity) = self.store.player_mut(player_id) else {
            return false;
        };
        progression::debug_reset_attributes(entity)
    }

    pub fn sandbox_debug_die(&mut self, player_id: PlayerId) -> bool {
        if !self.sandbox_mode {
            return false;
        }
        let eid = match self.store.player_entity_id(player_id) {
            Some(id) => id,
            None => return false,
        };
        // Debug "Die" is allowed even while Sigma state is active.
        let mut events = Vec::new();
        self.apply_death_progression(eid, &mut events);
        self.sandbox_respawn_player(eid);
        self.phase = GamePhase::Playing;
        self.phase_timer = 0.0;
        true
    }

    pub fn sandbox_reset(&mut self) -> bool {
        if !self.sandbox_mode {
            return false;
        }
        self.level = self.initial_level.clone();
        let spawn = self
            .level
            .spawn_points(ENZO_SIZE)
            .first()
            .copied()
            .unwrap_or(Vec2::ZERO);

        // Preserve character/profile customization and Sigma state. Reset to default
        // sandbox player state while keeping selected character/profile and state.
        let (character, profile, sigma_state) = self
            .store
            .player(0)
            .and_then(|e| e.player().map(|p| (p.character, p.visual_profile, p.sigma)))
            .unwrap_or((
                PlayableCharacter::Enzo,
                VisualProfile::default(),
                crate::entities::SigmaState::Off,
            ));

        self.store = EntityStore::new();
        let mut spec = EntitySpec::player(0, spawn);
        spec.visual_character = Some(character);
        spec.visual_profile = profile;
        let pid = self.store.spawn(spec);
        if let Some(entity) = self.store.get_mut(pid) {
            if let Some(player) = entity.player_mut() {
                player.character = character;
                player.visual_profile = profile;
                player.sigma = sigma_state;
                player.respawn = spawn;
            }
        }

        for spawn_def in &self.level.enemy_spawns {
            let pos = enemy_anchor(spawn_def.tile, &spawn_def.kind);
            spawn_enemy(&mut self.store, &spawn_def.kind, pos);
        }
        for spawn_def in &self.level.item_spawns {
            spawn_map_item(&mut self.store, spawn_def.tile, &spawn_def.kind);
        }

        self.tick = 0;
        self.phase = GamePhase::Playing;
        self.phase_timer = 0.0;
        self.pending_events.clear();
        true
    }

    pub fn sandbox_set_block(&mut self, tx: i32, ty: i32, block: BlockId) -> bool {
        if !self.sandbox_mode || tx < 0 || ty < 0 {
            return false;
        }
        self.level.set_block(tx as usize, ty as usize, block)
    }

    pub fn sandbox_remove_block(&mut self, tx: i32, ty: i32) -> bool {
        if !self.sandbox_mode || tx < 0 || ty < 0 {
            return false;
        }
        self.level.remove_block(tx as usize, ty as usize)
    }

    pub fn sandbox_spawn_enemy(&mut self, kind: &str, pos: Vec2) -> Option<EntityId> {
        if !self.sandbox_mode {
            return None;
        }
        if !(0.0..self.level.width_px()).contains(&pos.x)
            || !(0.0..self.level.height_px()).contains(&pos.y)
        {
            return None;
        }
        let id = match kind {
            "slime" | "" => self.store.spawn(EntitySpec::slime(pos)),
            "giant_slime" => self.store.spawn(EntitySpec::giant_slime(pos)),
            "betabot_jumper" => self.store.spawn(EntitySpec::betabot_jumper(pos)),
            "betabot_puncher" => self.store.spawn(EntitySpec::betabot_puncher(pos)),
            "betabot_flyer" => self.store.spawn(EntitySpec::betabot_flyer(pos)),
            "betabot_enzotella" => self.store.spawn(EntitySpec::betabot_enzotella(pos)),
            "betabot_mogger" => self.store.spawn(EntitySpec::betabot_mogger(pos)),
            "betabot_screamer" => self.store.spawn(EntitySpec::betabot_screamer(pos)),
            _ => return None,
        };
        Some(id)
    }

    pub fn sandbox_spawn_item(&mut self, kind: ItemKind, pos: Vec2) -> Option<EntityId> {
        if !self.sandbox_mode {
            return None;
        }
        if !(0.0..self.level.width_px()).contains(&pos.x)
            || !(0.0..self.level.height_px()).contains(&pos.y)
        {
            return None;
        }
        Some(self.store.spawn(EntitySpec::item(kind.data(), pos)))
    }

    pub fn sandbox_clear_dynamic_entities(&mut self) -> bool {
        if !self.sandbox_mode {
            return false;
        }
        let removable: Vec<EntityId> = self
            .store
            .iter()
            .filter(|entity| entity.is_enemy() || entity.is_projectile() || entity.is_item())
            .map(|entity| entity.id)
            .collect();
        for id in removable {
            self.store.despawn(id);
        }
        true
    }

    pub fn snapshot(&self) -> WorldSnapshot {
        let mut snapshot = WorldSnapshot {
            version: crate::snapshot::SNAPSHOT_VERSION,
            tick: self.tick,
            phase: self.phase,
            phase_timer: self.phase_timer,
            entities: Vec::new(),
            level_width: self.level.width_px(),
            level_height: self.level.height_px(),
            flag: self.level.flag_rect(),
            camera_hint: self.camera_hint(),
        };
        let tick = self.tick;
        snapshot.entities.extend(
            self.store
                .iter()
                .map(|e| crate::snapshot::EntitySnapshot::from_entity_at_tick(e, tick)),
        );
        snapshot
    }

    pub fn write_snapshot(&self, out: &mut WorldSnapshot) {
        out.version = crate::snapshot::SNAPSHOT_VERSION;
        out.tick = self.tick;
        out.phase = self.phase;
        out.phase_timer = self.phase_timer;
        out.level_width = self.level.width_px();
        out.level_height = self.level.height_px();
        out.flag = self.level.flag_rect();
        out.camera_hint = self.camera_hint();
        out.entities.clear();
        let tick = self.tick;
        out.entities.extend(
            self.store
                .iter()
                .map(|e| crate::snapshot::EntitySnapshot::from_entity_at_tick(e, tick)),
        );
    }

    fn camera_hint(&self) -> Vec2 {
        self.store
            .player(0)
            .map(|entity| entity.body.pos)
            .unwrap_or(Vec2::ZERO)
    }
}

fn enemy_anchor(tile: (usize, usize), kind: &str) -> Vec2 {
    let size = match kind {
        "slime" | "" => SLIME_SIZE,
        "giant_slime" => GIANT_SLIME_SIZE,
        "betabot_jumper" | "betabot_puncher" | "betabot_enzotella" | "betabot_mogger"
        | "betabot_screamer" => crate::entities::actors::betabot::BETABOT_SIZE,
        "betabot_flyer" => crate::entities::actors::betabot::BETABOT_FLYER_SIZE,
        _ => SLIME_SIZE,
    };
    Vec2::new(
        tile.0 as f32 * TILE_SIZE + (TILE_SIZE - size.x) * 0.5,
        (tile.1 as f32 + 1.0) * TILE_SIZE - size.y,
    )
}

fn spawn_enemy(store: &mut EntityStore, kind: &str, pos: Vec2) {
    match kind {
        "slime" | "" => {
            store.spawn(EntitySpec::slime(pos));
        }
        "giant_slime" => {
            store.spawn(EntitySpec::giant_slime(pos));
        }
        "betabot_jumper" => {
            store.spawn(EntitySpec::betabot_jumper(pos));
        }
        "betabot_puncher" => {
            store.spawn(EntitySpec::betabot_puncher(pos));
        }
        "betabot_flyer" => {
            store.spawn(EntitySpec::betabot_flyer(pos));
        }
        "betabot_enzotella" => {
            store.spawn(EntitySpec::betabot_enzotella(pos));
        }
        "betabot_mogger" => {
            store.spawn(EntitySpec::betabot_mogger(pos));
        }
        "betabot_screamer" => {
            store.spawn(EntitySpec::betabot_screamer(pos));
        }
        _ => {
            store.spawn(EntitySpec::slime(pos));
        }
    }
}

fn item_anchor(tile: (usize, usize), size: Vec2) -> Vec2 {
    Vec2::new(
        tile.0 as f32 * TILE_SIZE + (TILE_SIZE - size.x) * 0.5,
        (tile.1 as f32 + 1.0) * TILE_SIZE - size.y,
    )
}

fn spawn_map_item(store: &mut EntityStore, tile: (usize, usize), kind: &str) {
    let Some(item_kind) = ItemKind::from_id(kind) else {
        return;
    };
    let data = item_kind.data();
    let pos = item_anchor(tile, data.world_physics.collision_size);
    store.spawn(EntitySpec::item(data, pos));
}

fn crouch_sizes_for(entity: &crate::entities::Entity) -> Option<(Vec2, Vec2)> {
    if !entity.is_player() {
        return None;
    }
    match entity.visual_character.unwrap_or(PlayableCharacter::Enzo) {
        PlayableCharacter::Enzo => Some((ENZO_SIZE, ENZO_CROUCH_SIZE)),
        PlayableCharacter::Valentina => Some((VALENTINA_SIZE, VALENTINA_CROUCH_SIZE)),
    }
}

fn apply_crouch_posture(
    entity: &mut crate::entities::Entity,
    level: &Level,
    stand: Vec2,
    crouch: Vec2,
) {
    let wants_crouch =
        entity.locomotion.crouch_intent && (entity.body.on_ground || entity.locomotion.swimming);
    if wants_crouch {
        set_body_height_keep_feet(&mut entity.body, crouch);
        entity.locomotion.crouching = true;
        return;
    }

    if entity.locomotion.crouching || (entity.body.size.y - crouch.y).abs() < 0.01 {
        if can_stand_up(&entity.body, stand, level) {
            set_body_height_keep_feet(&mut entity.body, stand);
            entity.locomotion.crouching = false;
        } else {
            set_body_height_keep_feet(&mut entity.body, crouch);
            entity.locomotion.crouching = true;
        }
    } else if (entity.body.size.y - stand.y).abs() > 0.01
        && can_stand_up(&entity.body, stand, level)
    {
        set_body_height_keep_feet(&mut entity.body, stand);
    }
}

fn set_body_height_keep_feet(body: &mut crate::entities::Body, target: Vec2) {
    let bottom = body.bottom();
    body.size = target;
    body.pos.y = bottom - target.y;
}

fn can_stand_up(body: &crate::entities::Body, stand: Vec2, level: &Level) -> bool {
    let bottom = body.bottom();
    let top = bottom - stand.y;
    let rect = crate::math::Rect::new(body.pos.x, top, stand.x, stand.y);
    !level.rect_overlaps_solid(rect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{EquipSlot, ItemKind};
    use crate::input::ActionSlot;
    use crate::levels::LEVEL_1;
    use crate::skills::{LoadoutChange, LoadoutRequest, SkillId};

    #[test]
    fn apply_loadout_swaps_skills() {
        let mut world = World::new(LEVEL_1).unwrap();
        world
            .apply_loadout(
                0,
                LoadoutRequest::Assign {
                    slot: ActionSlot::Slot1,
                    skill: SkillId::Jump,
                },
            )
            .unwrap();
        // FlyingCape grants Fly skill level; equipping auto-assigns it.
        world.equip(0, &ItemKind::FlyingCape.data()).unwrap();
        let entity = world.store().player(0).unwrap();
        assert!(entity.skills.loadout.contains(SkillId::Fly));
        let fly_slot = entity.skills.loadout.slot_of(SkillId::Fly).unwrap();

        // Swapping two equipped available skills still works.
        let change = world
            .apply_loadout(
                0,
                LoadoutRequest::Assign {
                    slot: ActionSlot::Slot1,
                    skill: SkillId::Fly,
                },
            )
            .unwrap();
        assert!(matches!(change, LoadoutChange::Swapped { .. }));
        let entity = world.store().player(0).unwrap();
        assert_eq!(
            entity.skills.loadout.get(ActionSlot::Slot1),
            Some(SkillId::Fly)
        );
        assert_eq!(entity.skills.loadout.get(fly_slot), Some(SkillId::Jump));
    }

    #[test]
    fn direct_equip_replaces_same_slot() {
        let mut world = World::new(LEVEL_1).unwrap();
        world.equip(0, &ItemKind::Headphone.data()).unwrap();
        assert!(world.store().player(0).unwrap().equipped[EquipSlot::Head.index()].is_some());
        world.equip(0, &ItemKind::FlyingCape.data()).unwrap();
        assert!(world.store().player(0).unwrap().equipped[EquipSlot::Body.index()].is_some());
    }

    #[test]
    fn unequip_slot_drops_item_into_world() {
        let mut world = World::new(LEVEL_1).unwrap();
        world.equip(0, &ItemKind::Sneakers67.data()).unwrap();
        let items_before = world.store().items().count();
        assert!(world.unequip_slot(0, EquipSlot::Feet));
        let entity = world.store().player(0).unwrap();
        assert!(entity.equipped[EquipSlot::Feet.index()].is_none());
        assert_eq!(world.store().items().count(), items_before + 1);
    }

    #[test]
    fn unequip_clears_unavailable_skill_from_loadout() {
        let mut world = World::new(LEVEL_1).unwrap();
        world.equip(0, &ItemKind::EnzotellaGun.data()).unwrap();
        let player = world.store_mut().player_mut(0).unwrap();
        player
            .skills
            .loadout
            .assign(ActionSlot::Slot2, SkillId::EnzotellaShot);
        assert_eq!(
            player.skills.loadout.get(ActionSlot::Slot2),
            Some(SkillId::EnzotellaShot)
        );

        assert!(world.unequip_slot(0, EquipSlot::Hands));
        let player = world.store().player(0).unwrap();
        assert_eq!(player.skills.loadout.get(ActionSlot::Slot2), None);
    }

    #[test]
    fn set_visual_profile_updates_player_customization() {
        let mut world = World::new(LEVEL_1).unwrap();
        let profile = VisualProfile {
            skin_tone: 2,
            hair_style: 3,
            hair_color: 1,
            face: 2,
            outfit_top: 1,
            outfit_top_detail1: 4,
            outfit_top_detail2: 6,
            outfit_bottom: 1,
            shoes: 2,
        };
        assert!(world.set_visual_profile(0, profile));
        let entity = world.store().player(0).unwrap();
        assert_eq!(entity.player().unwrap().visual_profile, profile);
        assert_eq!(entity.player().unwrap().character, PlayableCharacter::Enzo);
    }

    #[test]
    fn sandbox_sigma_can_die_by_falling() {
        let mut world = World::new_sandbox(crate::levels::SANDBOX_LEVEL).unwrap();
        assert!(world.sandbox_set_sigma_mode(0, true));
        assert!(world.sandbox_debug_set_level(0, 3));
        let below = world.level().height_px() + FALL_DEATH_MARGIN + 32.0;
        if let Some(player) = world.store_mut().player_mut(0) {
            player.body.pos.y = below;
            player.body.vel.y = 500.0;
        }
        for _ in 0..10 {
            world.step(crate::input::TickInput::default());
        }
        let player = world.store().player(0).unwrap();
        let pdata = player.player().unwrap();
        assert!(player.health.is_alive()); // respawned in sandbox
        assert!(pdata.sigma.is_active());
        assert_eq!(pdata.level, 2);
        assert_ne!(world.phase(), GamePhase::Dead);
    }

    #[test]
    fn sandbox_death_reduces_unspent_first_and_takes_deficit_from_applied() {
        let mut world = World::new_sandbox(crate::levels::SANDBOX_LEVEL).unwrap();
        assert!(world.sandbox_debug_set_level(0, 3)); // 10 points with POINTS_PER_LEVEL=5
        if let Some(entity) = world.store_mut().player_mut(0) {
            // 7 applied, 3 unspent.
            let mut events = Vec::new();
            for attr in [
                crate::input::Attribute::Speed,
                crate::input::Attribute::Speed,
                crate::input::Attribute::Strength,
                crate::input::Attribute::Strength,
                crate::input::Attribute::Health,
                crate::input::Attribute::Health,
                crate::input::Attribute::Aura,
            ] {
                progression::allocate_point(entity, attr, &mut events);
            }
        }
        assert!(world.sandbox_debug_die(0));
        let player = world.store().player(0).unwrap();
        let pdata = player.player().unwrap();
        assert_eq!(pdata.level, 2);
        // 5 points lost: 3 unspent consumed, 2 removed from applied status.
        assert_eq!(pdata.points, 0);
        assert_eq!(pdata.xp, 0.0);
        let total = player.attributes.speed
            + player.attributes.strength
            + player.attributes.health
            + player.attributes.aura
            + player.attributes.ego;
        assert_eq!(total, 5);
        assert!(player.health.is_alive());
        assert_ne!(world.phase(), GamePhase::Dead);
    }

    #[test]
    fn sandbox_block_edit_and_spawns_work() {
        let mut world = World::new_sandbox(crate::levels::SANDBOX_LEVEL).unwrap();
        assert!(world.sandbox_set_block(5, 5, crate::map::BlockId::Block));
        assert_eq!(world.level().tile(5, 5), crate::map::Tile::BLOCK);
        assert!(world.sandbox_remove_block(5, 5));
        assert_eq!(world.level().tile(5, 5), crate::map::Tile::EMPTY);

        let enemy_count_before = world.store().enemies().count();
        assert!(world
            .sandbox_spawn_enemy("slime", crate::math::Vec2::new(200.0, 100.0))
            .is_some());
        assert_eq!(world.store().enemies().count(), enemy_count_before + 1);

        let item_count_before = world.store().items().count();
        assert!(world
            .sandbox_spawn_item(ItemKind::EnzotellaGun, crate::math::Vec2::new(240.0, 100.0))
            .is_some());
        assert_eq!(world.store().items().count(), item_count_before + 1);
    }

    #[test]
    fn item_gravity_is_modular_per_item_type() {
        let mut world = World::new_sandbox(crate::levels::SANDBOX_LEVEL).unwrap();
        let pos = crate::math::Vec2::new(240.0, 120.0);
        let falling = world
            .sandbox_spawn_item(ItemKind::EnzotellaGun, pos)
            .expect("sword item");
        let floating = world
            .sandbox_spawn_item(ItemKind::EnzotellaSmall, pos)
            .expect("floating item");

        for _ in 0..30 {
            world.step(crate::input::TickInput::default());
        }

        let falling_y = world.store().get(falling).unwrap().body.pos.y;
        let floating_y = world.store().get(floating).unwrap().body.pos.y;
        assert!(falling_y > pos.y + 1.0, "falling item should drop");
        assert!(
            (floating_y - pos.y).abs() < 0.01,
            "floating item should stay in place"
        );
    }

    #[test]
    fn touch_item_is_auto_consumed_on_overlap() {
        let mut world = World::new_sandbox(crate::levels::SANDBOX_LEVEL).unwrap();
        let player_pos = world.store().player(0).unwrap().body.pos;
        // Give enough aura to satisfy item requirements.
        if let Some(entity) = world.store_mut().player_mut(0) {
            entity.attributes.aura = 2;
            entity.stats = crate::entities::Stats::player(entity.attributes);
            let max_aura = entity.stats.max_aura;
            entity.health.current = (entity.stats.max_health - 1.0).max(1.0);
            if let Some(p) = entity.player_mut() {
                p.aura = max_aura;
            }
        }
        let health_before = world.store().player(0).unwrap().health.current;
        let item_id = world
            .sandbox_spawn_item(ItemKind::EnzotellaSmall, player_pos)
            .expect("consumable item");

        world.step(crate::input::TickInput::default());

        assert!(
            world.store().get(item_id).is_none(),
            "consumable item should be consumed"
        );
        let health_after = world.store().player(0).unwrap().health.current;
        assert!(
            health_after > health_before,
            "consumable item should heal on touch pickup"
        );
    }

    #[test]
    fn interact_item_requires_action_key_and_equips_directly() {
        let mut world = World::new_sandbox(crate::levels::SANDBOX_LEVEL).unwrap();
        // Remove default starting headphone so this test focuses on interact pickup.
        let player = world.store_mut().player_mut(0).unwrap();
        player.equipped[EquipSlot::Head.index()] = None;
        player.equipment = crate::entities::Equipment::from_equipped(&player.equipped);

        let player_pos = world.store().player(0).unwrap().body.pos;
        // Cap67 has no strict attribute barrier for pickup in this setup and equips to head.
        let item_id = world
            .sandbox_spawn_item(ItemKind::Headphone, player_pos)
            .expect("cap item");

        // No interact edge: item remains on the ground.
        world.step(crate::input::TickInput::default());
        assert!(world.store().get(item_id).is_some());
        assert!(world.store().player(0).unwrap().equipped[EquipSlot::Head.index()].is_none());

        // Interact edge: picked up and equipped directly (no inventory).
        let cmd = crate::input::PlayerCommand {
            interact: true,
            ..crate::input::PlayerCommand::none()
        };
        let input = crate::input::TickInput::single(cmd);
        world.step(input);

        assert!(world.store().get(item_id).is_none());
        let equipped = world.store().player(0).unwrap().equipped[EquipSlot::Head.index()];
        assert_eq!(equipped.map(|e| e.kind), Some(ItemKind::Headphone));
    }

    #[test]
    fn pickup_auto_assigns_unlocked_skill_to_empty_slot() {
        let mut world = World::new_sandbox(crate::levels::SANDBOX_LEVEL).unwrap();
        let player = world.store_mut().player_mut(0).unwrap();
        player.equipped[EquipSlot::Head.index()] = None;
        player.equipment = crate::entities::Equipment::from_equipped(&player.equipped);
        for slot in ActionSlot::ALL {
            if player.skills.loadout.get(slot) == Some(SkillId::Shout) {
                player.skills.loadout.clear(slot);
            }
        }
        assert!(!world
            .store()
            .player(0)
            .unwrap()
            .skills
            .loadout
            .contains(SkillId::Shout));

        let player_pos = world.store().player(0).unwrap().body.pos;
        let item_id = world
            .sandbox_spawn_item(ItemKind::Headphone, player_pos)
            .expect("headphone item");
        let cmd = crate::input::PlayerCommand {
            interact: true,
            ..crate::input::PlayerCommand::none()
        };
        world.step(crate::input::TickInput::single(cmd));

        assert!(world.store().get(item_id).is_none());
        let player = world.store().player(0).unwrap();
        assert_eq!(
            player.equipped[EquipSlot::Head.index()].map(|e| e.kind),
            Some(ItemKind::Headphone)
        );
        assert!(player.skills.loadout.contains(SkillId::Shout));
    }

    #[test]
    fn interact_pickup_prefers_higher_priority_when_items_overlap() {
        let mut world = World::new_sandbox(crate::levels::SANDBOX_LEVEL).unwrap();
        let player_pos = world.store().player(0).unwrap().body.pos;

        let mut low = ItemKind::Headphone.data();
        low.pickup = low.pickup.with_priority(0);
        let mut high = ItemKind::FlyingCape.data();
        high.pickup = high.pickup.with_priority(10);

        let low_id = world.spawn_item(low, player_pos);
        let high_id = world.spawn_item(high, player_pos);

        let cmd = crate::input::PlayerCommand {
            interact: true,
            ..crate::input::PlayerCommand::none()
        };
        world.step(crate::input::TickInput::single(cmd));

        assert!(
            world.store().get(high_id).is_none(),
            "higher-priority item should be taken by action button"
        );
        assert!(
            world.store().get(low_id).is_some(),
            "lower-priority overlapping item should remain"
        );
        let equipped_armor = world.store().player(0).unwrap().equipped[EquipSlot::Body.index()];
        assert_eq!(equipped_armor.map(|e| e.kind), Some(ItemKind::FlyingCape));
    }

    #[test]
    fn enzotella_variants_have_expected_sizes_healing_and_touch_behavior() {
        let cases = [
            (ItemKind::EnzotellaBig, Vec2::new(36.0, 36.0), 1.0),
            (ItemKind::EnzotellaMedium, Vec2::new(24.0, 24.0), 0.5),
            (ItemKind::EnzotellaSmall, Vec2::new(16.0, 16.0), 0.25),
        ];

        for (kind, expected_size, fraction) in cases {
            let mut world = World::new_sandbox(crate::levels::SANDBOX_LEVEL).unwrap();
            let player_pos = world.store().player(0).unwrap().body.pos;
            let id = world.spawn_item(kind.data(), player_pos);

            let item = world.store().get(id).unwrap();
            assert_eq!(item.body.size, expected_size, "{kind:?} size mismatch");
            let y0 = item.body.pos.y;

            // Full HP: not consumed/taken
            world.step(crate::input::TickInput::default());
            assert!(
                world.store().get(id).is_some(),
                "{kind:?} should not be consumed at full HP"
            );
            let player = world.store().player(0).unwrap();
            assert!((player.health.current - player.stats.max_health).abs() < f32::EPSILON);

            // Damaged: restores expected fraction and is consumed
            if let Some(entity) = world.store_mut().player_mut(0) {
                let max = entity.stats.max_health;
                entity.health.current = (max * 0.2).max(1.0);
            }
            let (before, max) = {
                let p = world.store().player(0).unwrap();
                (p.health.current, p.stats.max_health)
            };
            world.step(crate::input::TickInput::default());
            assert!(
                world.store().get(id).is_none(),
                "{kind:?} should be consumed when healing applies"
            );
            let after = world.store().player(0).unwrap().health.current;
            let expected = (before + max * fraction).min(max);
            assert!(
                (after - expected).abs() < 0.01,
                "{kind:?} expected heal {expected}, got {after}"
            );

            // No gravity over time
            let id2 = world.spawn_item(
                kind.data(),
                crate::math::Vec2::new(player_pos.x + 220.0, y0),
            );
            for _ in 0..30 {
                world.step(crate::input::TickInput::default());
            }
            let y1 = world.store().get(id2).unwrap().body.pos.y;
            assert!((y1 - y0).abs() < 0.01, "{kind:?} should have no gravity");
        }
    }

    #[test]
    fn map_legend_can_spawn_items() {
        let src = "name: item map\n\n[legend]\n. = block:empty\n# = block:ground\nP = marker:player\nN = item:enzotella\nM = item:enzotella_medium\nS = item:enzotella_small\n\n[map]\nP.NMS.\n######\n";
        let world = World::new(src).unwrap();
        assert_eq!(world.level().item_spawns.len(), 3);
        assert_eq!(world.level().item_spawns[0].kind, "enzotella");
        assert_eq!(world.level().item_spawns[1].kind, "enzotella_medium");
        assert_eq!(world.level().item_spawns[2].kind, "enzotella_small");
        let kinds: Vec<_> = world
            .store()
            .items()
            .filter_map(|e| e.item().map(|i| i.kind))
            .collect();
        assert!(kinds.contains(&ItemKind::EnzotellaBig));
        assert!(kinds.contains(&ItemKind::EnzotellaMedium));
        assert!(kinds.contains(&ItemKind::EnzotellaSmall));
    }

    #[test]
    fn giant_slime_splits_into_three_slimes_on_death() {
        let mut world = World::new_sandbox(crate::levels::SANDBOX_LEVEL).unwrap();
        let pos = crate::math::Vec2::new(300.0, 200.0);
        let id = world
            .sandbox_spawn_enemy("giant_slime", pos)
            .expect("giant slime should spawn in sandbox");

        // Stronger than regular slime.
        let giant = world.store().get(id).unwrap();
        let slime = crate::entities::EntitySpec::slime(crate::math::Vec2::ZERO);
        assert!(giant.stats.max_health > slime.stats.max_health);
        assert!(
            giant.enemy().copied().unwrap().contact_damage
                > slime.kind.enemy().copied().unwrap().contact_damage
        );
        assert_eq!(
            giant.enemy().copied().unwrap().species,
            crate::entities::EnemySpecies::GiantSlime
        );

        // Kill it and wait for death/despawn delay.
        world.store_mut().get_mut(id).unwrap().health.current = 0.0;
        let ticks = ((crate::world::ENEMY_DEATH_DELAY / crate::DT).ceil() as usize) + 2;
        for _ in 0..ticks {
            world.step(crate::input::TickInput::default());
        }

        assert!(
            world.store().get(id).is_none(),
            "giant slime should despawn after death delay"
        );
        let spawned_slimes: Vec<_> = world
            .store()
            .iter()
            .filter(|e| {
                e.enemy()
                    .is_some_and(|d| d.species == crate::entities::EnemySpecies::Slime)
            })
            .collect();
        assert_eq!(
            spawned_slimes.len(),
            3,
            "giant slime should split into 3 regular slimes"
        );
    }

    #[test]
    fn map_legend_can_spawn_giant_slime() {
        let src = "name: slime map\n\n[legend]\n. = block:empty\n# = block:ground\nP = marker:player\nG = enemy:giant_slime\nE = enemy:slime\n\n[map]\nP.GE\n####\n";
        let world = World::new(src).unwrap();
        assert_eq!(world.level().enemy_spawns.len(), 2);
        let species: Vec<_> = world
            .store()
            .iter()
            .filter_map(|e| e.enemy().map(|d| d.species))
            .collect();
        assert!(species.contains(&crate::entities::EnemySpecies::Slime));
        assert!(species.contains(&crate::entities::EnemySpecies::GiantSlime));
    }

    #[test]
    fn level_clear_grants_clear_xp_metadata() {
        let src = r#"
name: clear xp
world: 1
background: 1
music: 1
stage: 1

[legend]
. = block:empty
# = block:ground
P = marker:player
F = marker:flag clear_xp=120

[map]
P...F
#####
"#;
        let mut world = World::new(src).unwrap();
        let flag = world.level().flag_rect().unwrap();
        if let Some(player) = world.store_mut().player_mut(0) {
            player.body.pos = crate::math::Vec2::new(flag.x, flag.y);
            player.body.size = crate::math::Vec2::new(flag.w, flag.h);
            player.body.vel = crate::math::Vec2::ZERO;
            player.body.on_ground = true;
        }
        let before_xp = world.store().player(0).unwrap().player().unwrap().xp;
        world.step(crate::input::TickInput::default());
        let after = world.store().player(0).unwrap().player().unwrap();
        assert_eq!(world.phase(), GamePhase::Victory);
        assert!((after.xp - (before_xp + 120.0)).abs() < 0.01);
    }
}
