//! Catálogo de skills de slot, loadout e dispatch.
//!
//! Skills ocupam [`crate::input::ActionSlot`] e são escolhidas pelo jogador via
//! [`Loadout`]. Andar e SixSeven ficam em [`crate::mechanics`], fora dos slots.

pub mod dash;
pub mod fly;
pub mod jump;
pub mod loadout;
pub mod mogging;
pub mod nutella_shot;
pub mod punch;
pub mod registry;
pub mod requirements;
pub mod shout;

pub use loadout::{Loadout, LoadoutChange, LoadoutError, LoadoutRequest};
pub use requirements::{EntityType, Requirements, SkillContext, SkillLock};

use crate::entities::{Body, EntityId, EntityStore, Stats, TeamId};
use crate::events::{GameEvent, SkillRejectReason};
use crate::input::{ActionSlot, PlayerCommand, SlotInput};
use crate::map::Level;
use crate::math::Rect;
use crate::physics;

/// Identidade estável de uma skill equipável.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum SkillId {
    Jump,
    Dash,
    Fly,
    Melee,
    Mogging,
    NutellaShot,
    Shout,
}

/// Bônus/níveis de skill indexados por [`SkillId::index`].
pub type SkillLevels = [u8; 7];
pub const NO_SKILL_LEVELS: SkillLevels = [0; 7];

pub const fn skill_level(levels: &SkillLevels, skill: SkillId) -> u8 {
    levels[skill.index()]
}

pub fn set_skill_level(levels: &mut SkillLevels, skill: SkillId, value: u8) {
    levels[skill.index()] = value;
}

pub fn add_skill_levels(a: SkillLevels, b: SkillLevels) -> SkillLevels {
    let mut out = [0u8; 7];
    let mut i = 0;
    while i < 7 {
        out[i] = a[i].saturating_add(b[i]);
        i += 1;
    }
    out
}

pub fn active_skill_tier(def: &SkillDef, effective_level: u8) -> Option<u8> {
    let mut active = None;
    let mut i = 0;
    while i < def.progression.len() {
        let tier = def.progression[i];
        if tier <= effective_level {
            active = Some(tier);
        }
        i += 1;
    }
    active
}

impl SkillId {
    pub fn effective_level(self, context: SkillContext) -> u8 {
        let def = self.def();
        context.effective_skill_level(self, def.base_skill_level)
    }

    pub fn active_tier(self, context: SkillContext) -> Option<u8> {
        active_skill_tier(self.def(), self.effective_level(context))
    }

    pub fn tier_steps(self, context: SkillContext) -> i32 {
        let def = self.def();
        let Some(active) = self.active_tier(context) else {
            return 0;
        };
        let mut min_index = 0usize;
        while min_index < def.progression.len() && def.progression[min_index] < def.min_skill_level
        {
            min_index += 1;
        }
        let mut active_index = min_index;
        let mut i = min_index;
        while i < def.progression.len() {
            if def.progression[i] <= active {
                active_index = i;
            }
            i += 1;
        }
        active_index.saturating_sub(min_index) as i32
    }

    pub fn availability(self, context: SkillContext) -> Result<(), SkillLock> {
        let def = self.def();
        let effective = self.effective_level(context);
        if effective < def.min_skill_level {
            return Err(SkillLock::SkillLevel {
                required: def.min_skill_level,
                current: effective,
            });
        }
        def.requirements.check(context, effective)
    }

    pub fn effective_cooldown(self, context: SkillContext) -> f32 {
        if self == SkillId::Mogging {
            let tier = self.active_tier(context).unwrap_or(1);
            return mogging::tier_params(tier).cooldown;
        }
        let def = self.def();
        let steps = self.tier_steps(context).max(0) as f32;
        (def.cooldown * 0.95f32.powf(steps)).max(0.0)
    }

    pub fn effective_aura_cost(self, context: SkillContext) -> f32 {
        if self == SkillId::Mogging {
            let tier = self.active_tier(context).unwrap_or(1);
            return mogging::tier_params(tier).aura_cost;
        }
        self.def().aura_cost
    }
}

/// Damage preview values for UI/details, computed from core formulas and current stats.
/// Returns an empty vec for non-damaging skills.
pub fn damage_preview(
    skill: SkillId,
    context: SkillContext,
    stats: &crate::entities::Stats,
    attributes: &crate::entities::Attributes,
) -> Vec<f32> {
    let steps = skill.tier_steps(context).max(0) as f32;
    let scale = 1.0 + 0.10 * steps;
    let ego = attributes.ego as f32;
    match skill {
        SkillId::Melee => {
            vec![(stats.melee_damage() * scale).round().max(1.0)]
        }
        SkillId::Mogging => {
            let tier = skill.active_tier(context).unwrap_or(1);
            let params = mogging::tier_params(tier);
            let damage = stats.mogging_damage + ego * params.damage_bonus_ego;
            vec![damage.max(0.0)]
        }
        SkillId::NutellaShot => {
            let damage = (nutella_shot::DAMAGE * scale + ego * 0.5 * (1.0 + 0.25 * steps))
                .round()
                .max(1.0);
            vec![damage]
        }
        SkillId::Shout => {
            let damage = (shout::DAMAGE * scale + ego * 0.5 * (1.0 + 0.25 * steps))
                .round()
                .max(1.0);
            vec![damage]
        }
        _ => Vec::new(),
    }
}

/// Calculation breakdowns for skill UI/details (formulas and interfering factors).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillCalcInfo {
    pub damage: Option<String>,
    pub range: Option<String>,
    pub knockback: Option<String>,
}

fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.001 {
        format!("{:.0}", v.round())
    } else {
        format!("{:.2}", v)
    }
}

/// Returns calculation breakdowns (damage/range/knockback) for UI details.
/// Simple factor breakdown (no formulas). Factors with zero contribution are omitted.
pub fn calc_info(
    skill: SkillId,
    context: SkillContext,
    stats: &crate::entities::Stats,
    attributes: &crate::entities::Attributes,
) -> SkillCalcInfo {
    let effective_level = skill.effective_level(context);
    let tier = skill.active_tier(context);
    let steps = skill.tier_steps(context).max(0);
    let steps_f = steps as f32;
    let scale = 1.0 + 0.10 * steps_f;
    let ego = attributes.ego as f32;
    let strength = attributes.strength;

    let tier_text = tier
        .map(|t| t.to_string())
        .unwrap_or_else(|| "-".to_owned());
    let is_zero = |v: f32| v.abs() < 0.001;

    match skill {
        SkillId::Melee => {
            let base_melee = stats.melee_damage();
            let scaled_base = base_melee * scale;
            let scaling_bonus = scaled_base - base_melee;
            let total = scaled_base.round().max(1.0);
            let base_range = punch::MELEE_RANGE;
            let range = base_range * scale;
            let range_bonus = range - base_range;

            let mut damage_lines = vec![
                "Damage (physical)".to_owned(),
                format!("- Strength: {strength} pts -> base {}", fmt_num(base_melee)),
            ];
            if !is_zero(scaling_bonus) {
                damage_lines.push(format!(
                    "- Skill level: eff. {effective_level} (tier {tier_text}, includes item bonuses) -> +{}",
                    fmt_num(scaling_bonus)
                ));
            }
            damage_lines.push(format!("- Total: {}", fmt_num(total)));

            let mut range_lines = vec![
                "Range".to_owned(),
                format!("- Base: {} px", fmt_num(base_range)),
            ];
            if !is_zero(range_bonus) {
                range_lines.push(format!(
                    "- Skill level: eff. {effective_level} (tier {tier_text}, includes item bonuses) -> +{} px",
                    fmt_num(range_bonus)
                ));
            }
            range_lines.push(format!("- Total: {} px", fmt_num(range)));

            SkillCalcInfo {
                damage: Some(damage_lines.join("\n")),
                range: Some(range_lines.join("\n")),
                knockback: Some(format!(
                    "Knockback\n- Push on hit: {} px/s\n- Upward lift: yes\n- Stun: {} s\n- Total: fixed knockback",
                    fmt_num(punch::PUNCH_KNOCKBACK_SPEED),
                    fmt_num(punch::PUNCH_KNOCKBACK_STUN)
                )),
            }
        }
        SkillId::Mogging => {
            let active_tier = tier.unwrap_or(1);
            let params = mogging::tier_params(active_tier);
            let base_damage = stats.mogging_damage; // Ego-based aura attack power
            let ego_tier_bonus = ego * params.damage_bonus_ego;
            let total = (base_damage + ego_tier_bonus).max(0.0);
            let approx_range = params.speed * params.lifetime;

            let mut damage_lines = vec![
                "Damage".to_owned(),
                format!(
                    "- Ego: {} pts -> base {}",
                    fmt_num(ego),
                    fmt_num(base_damage)
                ),
            ];
            if !is_zero(ego_tier_bonus) {
                damage_lines.push(format!(
                    "- Skill tier {active_tier} (skill level {effective_level}, includes item bonuses): +{} from Ego",
                    fmt_num(ego_tier_bonus)
                ));
            } else {
                damage_lines.push(format!(
                    "- Skill tier {active_tier} (skill level {effective_level}, includes item bonuses)"
                ));
            }
            damage_lines.push(format!(
                "- Total: {} per hit ({} projectile(s))",
                fmt_num(total),
                params.projectiles
            ));

            let range_lines = [
                "Range".to_owned(),
                format!(
                    "- Skill tier {active_tier} (skill level {effective_level}, includes item bonuses): sets projectile travel"
                ),
                format!(
                    "- Total: ~{} px (speed {} px/s, lifetime {} s)",
                    fmt_num(approx_range),
                    fmt_num(params.speed),
                    fmt_num(params.lifetime)
                ),
            ];

            SkillCalcInfo {
                damage: Some(damage_lines.join("\n")),
                range: Some(range_lines.join("\n")),
                knockback: Some("Knockback\n- Total: none".to_owned()),
            }
        }
        SkillId::NutellaShot => {
            let base_damage = nutella_shot::DAMAGE;
            let scaled_base = base_damage * scale;
            let scaling_bonus = scaled_base - base_damage;
            let ego_bonus = ego * 0.5 * (1.0 + 0.25 * steps_f);
            let total = (scaled_base + ego_bonus).round().max(1.0);
            let speed = nutella_shot::SPEED * scale;
            let lifetime = nutella_shot::LIFETIME * scale;
            let approx_range = speed * lifetime;
            let base_range = nutella_shot::SPEED * nutella_shot::LIFETIME;
            let range_bonus = approx_range - base_range;

            let mut damage_lines = vec![
                "Damage".to_owned(),
                format!("- Base: {}", fmt_num(base_damage)),
            ];
            if !is_zero(scaling_bonus) {
                damage_lines.push(format!(
                    "- Skill level: eff. {effective_level} (tier {tier_text}, includes item bonuses) -> +{}",
                    fmt_num(scaling_bonus)
                ));
            }
            if !is_zero(ego_bonus) {
                damage_lines.push(format!(
                    "- Ego: {} pts -> +{}",
                    fmt_num(ego),
                    fmt_num(ego_bonus)
                ));
            }
            damage_lines.push("- Requires: Nutella Gun (equipment)".to_owned());
            damage_lines.push(format!("- Total: {}", fmt_num(total)));

            let mut range_lines = vec![
                "Range".to_owned(),
                format!("- Base: ~{} px", fmt_num(base_range)),
            ];
            if !is_zero(range_bonus) {
                range_lines.push(format!(
                    "- Skill level: eff. {effective_level} (tier {tier_text}, includes item bonuses) -> +~{} px",
                    fmt_num(range_bonus)
                ));
            }
            range_lines.push("- Requires: Nutella Gun (equipment)".to_owned());
            range_lines.push(format!("- Total: ~{} px", fmt_num(approx_range)));

            SkillCalcInfo {
                damage: Some(damage_lines.join("\n")),
                range: Some(range_lines.join("\n")),
                knockback: Some("Knockback\n- Total: none".to_owned()),
            }
        }
        SkillId::Shout => {
            let base_damage = shout::DAMAGE;
            let scaled_base = base_damage * scale;
            let damage_scaling_bonus = scaled_base - base_damage;
            let ego_bonus = ego * 0.5 * (1.0 + 0.25 * steps_f);
            let total = (scaled_base + ego_bonus).round().max(1.0);

            let base_range = shout::RANGE;
            let scaled_range = base_range * scale;
            let range_scaling_bonus = scaled_range - base_range;
            let range_ego_bonus = ego * 2.0 * scale;
            let range = scaled_range + range_ego_bonus;

            let base_kb = shout::KNOCKBACK;
            let kb = base_kb * scale;
            let kb_bonus = kb - base_kb;

            let mut damage_lines = vec![
                "Damage".to_owned(),
                format!("- Base: {}", fmt_num(base_damage)),
            ];
            if !is_zero(damage_scaling_bonus) {
                damage_lines.push(format!(
                    "- Skill level: eff. {effective_level} (tier {tier_text}, includes item bonuses) -> +{}",
                    fmt_num(damage_scaling_bonus)
                ));
            }
            if !is_zero(ego_bonus) {
                damage_lines.push(format!(
                    "- Ego: {} pts -> +{}",
                    fmt_num(ego),
                    fmt_num(ego_bonus)
                ));
            }
            damage_lines.push(format!("- Total: {}", fmt_num(total)));

            let mut range_lines = vec![
                "Range".to_owned(),
                format!("- Base: {} px", fmt_num(base_range)),
            ];
            if !is_zero(range_scaling_bonus) {
                range_lines.push(format!(
                    "- Skill level: eff. {effective_level} (tier {tier_text}, includes item bonuses) -> +{} px",
                    fmt_num(range_scaling_bonus)
                ));
            }
            if !is_zero(range_ego_bonus) {
                range_lines.push(format!(
                    "- Ego: {} pts -> +{} px",
                    fmt_num(ego),
                    fmt_num(range_ego_bonus)
                ));
            }
            range_lines.push(format!("- Total: {} px", fmt_num(range)));

            let mut knockback_lines = vec![
                "Knockback".to_owned(),
                format!("- Base push: {} px/s", fmt_num(base_kb)),
            ];
            if !is_zero(kb_bonus) {
                knockback_lines.push(format!(
                    "- Skill level: eff. {effective_level} (tier {tier_text}, includes item bonuses) -> +{} px/s",
                    fmt_num(kb_bonus)
                ));
            }
            knockback_lines.push(format!("- Total: {} px/s push + upward lift", fmt_num(kb)));

            SkillCalcInfo {
                damage: Some(damage_lines.join("\n")),
                range: Some(range_lines.join("\n")),
                knockback: Some(knockback_lines.join("\n")),
            }
        }
        _ => SkillCalcInfo::default(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SkillCategory {
    Movement,
    Attack,
    Utility,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SkillSource {
    Innate,
    Progression,
    Equipment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Activation {
    Press,
    Hold,
    PressHold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SkillTiming {
    PrePhysics,
    PostPhysics,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillAssets {
    pub icon: &'static str,
    pub entity: Option<&'static str>,
    pub particles: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkillDef {
    pub id: SkillId,
    pub category: SkillCategory,
    pub source: SkillSource,
    pub activation: Activation,
    pub requirements: Requirements,
    /// Innate/base skill level (without equipment bonuses).
    pub base_skill_level: u8,
    /// Minimum effective skill level required to unlock/use the skill.
    pub min_skill_level: u8,
    /// Progression tiers for this skill (ascending). Active tier is the highest <= effective level.
    pub progression: &'static [u8],
    pub aura_cost: f32,
    pub cooldown: f32,
    pub timing: SkillTiming,
    pub can_use_underwater: bool,
    pub assets: SkillAssets,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillResult {
    Idle,
    Started,
    Active,
    Rejected(SkillRejectReason),
}

/// Contexto mínimo para skills pós-física (posição já integrada).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkillActivation<'a> {
    pub entity_id: EntityId,
    pub slot: ActionSlot,
    pub input: SlotInput,
    pub move_x: i8,
    pub move_y: i8,
    pub rect: Rect,
    pub facing: i8,
    pub aura: f32,
    pub stats: &'a Stats,
    pub team: TeamId,
    pub tick: u64,
}

/// Estado tipado de todas as skills. Sempre existe; só as equipadas respondem.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skills {
    pub loadout: Loadout,
    pub cooldowns: [f32; SkillId::COUNT],
    pub jump: jump::State,
    pub dash: dash::State,
    pub fly: fly::State,
    pub punch: punch::State,
    pub mogging: mogging::State,
    pub nutella_shot: nutella_shot::State,
    pub shout: shout::State,
    up_jump_prev: bool,
}

impl Skills {
    /// Reconcile loadout after equipment/attribute changes:
    /// - clears skills that are no longer available
    /// - auto-assigns newly available skills to the first empty slots
    ///
    /// Returns (unlocked, locked).
    pub fn reconcile_after_equipment_change(
        &mut self,
        before_ctx: SkillContext,
        after_ctx: SkillContext,
    ) -> (Vec<SkillId>, Vec<SkillId>) {
        let before_available: Vec<SkillId> = SkillId::ALL
            .iter()
            .copied()
            .filter(|skill| skill.availability(before_ctx).is_ok())
            .collect();
        let unlocked: Vec<SkillId> = SkillId::ALL
            .iter()
            .copied()
            .filter(|skill| {
                skill.availability(after_ctx).is_ok() && !before_available.contains(skill)
            })
            .collect();
        let locked: Vec<SkillId> = self
            .loadout
            .clear_unavailable(after_ctx)
            .into_iter()
            .map(|(_, skill)| skill)
            .collect();
        for skill in &unlocked {
            if self.loadout.contains(*skill) {
                continue;
            }
            if let Some(slot) = crate::input::ActionSlot::ALL
                .iter()
                .copied()
                .find(|slot| self.loadout.get(*slot).is_none())
            {
                self.loadout.assign(slot, *skill);
            }
        }
        // Safety: disable active states for skills that are no longer usable.
        if SkillId::Fly.availability(after_ctx).is_err() || !self.has(SkillId::Fly) {
            self.fly.active = false;
            self.fly.horizontal_intent = 0;
            self.fly.vertical_intent = 0;
        }
        if SkillId::Dash.availability(after_ctx).is_err() || !self.has(SkillId::Dash) {
            self.dash.pending = false;
        }
        (unlocked, locked)
    }

    pub fn player_default() -> Self {
        Self {
            loadout: Loadout::player_default(),
            ..Self::default()
        }
    }

    pub fn enemy() -> Self {
        Self::default()
    }

    pub fn none() -> Self {
        Self::default()
    }

    pub fn has(&self, id: SkillId) -> bool {
        self.loadout.contains(id)
    }

    pub fn cooldown(&self, id: SkillId) -> f32 {
        self.cooldowns[id.index()]
    }

    pub fn set_cooldown(&mut self, id: SkillId, value: f32) {
        self.cooldowns[id.index()] = value.max(0.0);
    }

    pub fn is_active(&self, id: SkillId) -> bool {
        match id {
            SkillId::Jump => false,
            SkillId::Dash => self.dash.is_active(),
            SkillId::Fly => self.fly.active,
            SkillId::Melee => self.punch.anim_timer > 0.0,
            SkillId::Mogging => false,
            SkillId::NutellaShot => false,
            SkillId::Shout => self.shout.anim_timer > 0.0,
        }
    }

    /// Aplica intenção contínua para skills pré-física equipadas.
    pub fn apply_intent(&mut self, command: PlayerCommand, body: &Body, context: SkillContext) {
        self.jump.held = false;
        self.dash.intent_x = command.move_x.clamp(-1, 1);

        let mut fly_toggle = false;
        for (slot, skill) in self.loadout.iter() {
            if skill.availability(context).is_err() {
                continue;
            }
            let input = command.slots[slot.index()];
            match skill {
                SkillId::Jump => {
                    self.jump.held |= input.held;
                    if input.pressed {
                        self.jump.buffer = jump::JUMP_BUFFER_TIME;
                    }
                }
                SkillId::Dash => {
                    if input.pressed {
                        self.dash.request(body.facing);
                    }
                }
                SkillId::Fly => {
                    if input.pressed && self.cooldown(SkillId::Fly) <= 0.0 {
                        fly_toggle = true;
                    }
                }
                _ => {}
            }
        }

        let fly_available = self.has(SkillId::Fly) && SkillId::Fly.availability(context).is_ok();
        if !fly_available {
            self.fly.active = false;
        } else if fly_toggle {
            self.fly.active = !self.fly.active;
        }
        if self.fly.active {
            // Direction is controlled while flying; up key never triggers flying.
            self.fly.horizontal_intent = command.move_x.clamp(-1, 1);
            self.fly.vertical_intent = command.move_y.clamp(-1, 1);
        } else {
            self.fly.horizontal_intent = 0;
            self.fly.vertical_intent = 0;
        }

        // Move up must always trigger jump, even if Jump is not equipped in any slot.
        let up_now = command.move_y < 0;
        self.jump.held |= up_now;
        if up_now && !self.up_jump_prev {
            self.jump.buffer = jump::JUMP_BUFFER_TIME;
        }
        self.up_jump_prev = up_now;
    }

    /// Avança mecânicas pré-física e integra o corpo.
    #[allow(clippy::too_many_arguments)]
    pub fn step_physics(
        &mut self,
        body: &mut Body,
        stats: &Stats,
        level: &Level,
        locomotion_speed_factor: f32,
        dt: f32,
        locomotion: &mut crate::mechanics::Locomotion,
        context: SkillContext,
        aura: &mut f32,
    ) {
        let in_water = level.rect_overlaps_fluid(body.rect());
        let on_ladder = level.rect_overlaps_climbable(body.rect());
        locomotion.swimming = in_water;
        let wants_climb = locomotion.vertical_intent != 0;
        locomotion.climbing = on_ladder && (wants_climb || locomotion.climbing);

        // walk tick já acontece em Locomotion::tick no world; aqui só usa estado.
        self.jump.tick(body, dt);
        self.dash.tick(dt);

        // SixSeven tick já acontece em Locomotion::tick.

        if SkillId::Fly.availability(context).is_err() || !self.has(SkillId::Fly) {
            self.fly.active = false;
            self.fly.horizontal_intent = 0;
            self.fly.vertical_intent = 0;
        }
        if SkillId::Dash.availability(context).is_err() || !self.has(SkillId::Dash) {
            self.dash.pending = false;
        }

        if in_water && !SkillId::Dash.def().can_use_underwater {
            self.dash.pending = false;
        }
        if self.has(SkillId::Dash)
            && SkillId::Dash.availability(context).is_ok()
            && (SkillId::Dash.def().can_use_underwater || !in_water)
            && self.cooldown(SkillId::Dash) <= 0.0
            && *aura >= SkillId::Dash.effective_aura_cost(context)
            && self.dash.try_start(body, locomotion.walk.intent_x)
        {
            *aura -= SkillId::Dash.effective_aura_cost(context);
            self.set_cooldown(SkillId::Dash, dash::DASH_COOLDOWN);
        } else if self.dash.pending
            && (*aura < SkillId::Dash.effective_aura_cost(context)
                || self.cooldown(SkillId::Dash) > 0.0
                || self.dash.active > 0.0)
        {
            self.dash.pending = false;
        }
        // Jump is always available via MoveUp intent.
        if locomotion.climbing {
            // Consume jump buffer while climbing so MoveUp climbs instead of jumping.
            // Jump slot presses still work (they also set buffer) but we prefer climb hold.
            if self.jump.buffer > 0.0 && !self.jump.held {
                // no-op: keep buffer? better clear to avoid surprise jump on detach
            }
            self.jump.buffer = 0.0;
            self.jump.coyote = 0.0;
            body.on_ground = false;
        } else if in_water {
            self.apply_swim_jump(body, stats);
        } else {
            self.jump.update(body, stats);
        }

        let speed_factor = if in_water {
            locomotion_speed_factor * 0.65
        } else if locomotion.climbing {
            locomotion_speed_factor * 0.45
        } else {
            locomotion_speed_factor
        };
        self.update_horizontal(body, stats, speed_factor, dt, locomotion);
        self.update_vertical(
            body,
            dt,
            in_water,
            locomotion.climbing,
            locomotion.vertical_intent,
        );
        physics::integrate(body, level, dt);

        if body.on_ground {
            self.jump.coyote = jump::COYOTE_TIME;
            locomotion.climbing = locomotion.climbing && on_ladder && wants_climb;
        }
        if !level.rect_overlaps_climbable(body.rect()) {
            locomotion.climbing = false;
        }
        // fly.active is set by apply_intent (hold) and may be cleared by world when aura is depleted.
    }

    fn update_horizontal(
        &mut self,
        body: &mut Body,
        stats: &Stats,
        speed_factor: f32,
        dt: f32,
        locomotion: &mut crate::mechanics::Locomotion,
    ) {
        if self.is_active(SkillId::Dash) {
            body.vel.x = self.dash.direction as f32 * dash::DASH_SPEED;
            return;
        }
        if self.fly.active {
            // Horizontal flight is controlled in update_vertical/fly.update.
            return;
        }
        if locomotion.has_walk() {
            let was_ground = body.on_ground;
            // Use ground-like control while climbing to avoid slippery/non-stop horizontal drift.
            body.on_ground = body.on_ground || locomotion.climbing;
            locomotion.walk.update(body, stats, speed_factor, dt);
            body.on_ground = was_ground;
        }
        if locomotion.climbing && locomotion.walk.intent_x == 0 {
            body.vel.x *= 0.7;
        }
    }

    fn update_vertical(
        &mut self,
        body: &mut Body,
        dt: f32,
        in_water: bool,
        climbing: bool,
        vertical_intent: i8,
    ) {
        if self.is_active(SkillId::Dash) {
            body.vel.y = body.vel.y.min(0.0);
            return;
        }
        if self.fly.active {
            self.fly.update(body, dt);
            return;
        }
        if climbing {
            const CLIMB_SPEED: f32 = 120.0;
            body.vel.y = vertical_intent as f32 * CLIMB_SPEED;
            body.on_ground = false;
            return;
        }
        if in_water {
            // Reduced gravity and capped sink speed while submerged.
            body.vel.y = (body.vel.y + physics::GRAVITY * 0.35 * dt).min(220.0);
            body.on_ground = false;
            return;
        }
        physics::apply_gravity(body, dt);
    }

    fn apply_swim_jump(&mut self, body: &mut Body, stats: &Stats) {
        let swim_up = stats.jump_speed * 0.55;
        if self.jump.buffer > 0.0 {
            body.vel.y = -swim_up;
            self.jump.buffer = 0.0;
            self.jump.coyote = 0.0;
            self.jump.cut_pending = true;
        } else if self.jump.held {
            // Keep swimming upward while jump/up is held.
            body.vel.y = body.vel.y.min(-swim_up * 0.55);
        }
        if self.jump.cut_pending && !self.jump.held && body.vel.y < 0.0 {
            body.vel.y *= 0.7;
            self.jump.cut_pending = false;
        }
        if body.vel.y >= 0.0 {
            self.jump.cut_pending = false;
        }
    }

    /// Ativa skills pós-física para uma entidade. Retorna `(result, spend_aura)`.
    pub fn activate_post_physics(
        &mut self,
        act: SkillActivation<'_>,
        store: &mut EntityStore,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mut any_started = false;
        for (slot, skill) in self.loadout.iter() {
            let def = skill.def();
            if def.timing != SkillTiming::PostPhysics {
                continue;
            }
            let input = if act.slot == slot {
                act.input
            } else {
                SlotInput::default()
            };
            // Centraliza por entidade: usamos o input da entidade inteira; chamamos
            // por slot no caller? Não - caller itera entidades e passa input do slot?
            // Simplificação: o caller passa o slot pressionado. Aqui verificamos.
            let _ = (slot, input);
        }
        let _ = (act, store, events, &mut any_started);
        any_started
    }

    /// Avança cooldowns e timers internos. Roda depois da ativação.
    pub fn tick(&mut self, dt: f32) {
        for cd in &mut self.cooldowns {
            *cd = (*cd - dt).max(0.0);
        }
        self.jump.tick_timers(dt);
        self.dash.tick_timers(dt);
        self.punch.tick(dt);
        self.mogging.tick(dt);
        self.nutella_shot.tick(dt);
        self.shout.tick(dt);
    }

    pub fn reset(&mut self) {
        let loadout = self.loadout;
        *self = Self::none();
        self.loadout = loadout;
    }
}

/// Verifica se a ativação dispara para o modo da skill.
pub fn should_activate(activation: Activation, input: SlotInput) -> bool {
    match activation {
        Activation::Press => input.pressed,
        Activation::Hold => input.held,
        Activation::PressHold => input.pressed || input.held,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_ids_have_stable_indices() {
        for (index, skill) in SkillId::ALL.iter().copied().enumerate() {
            assert_eq!(skill.index(), index);
            assert_eq!(skill.def().id, skill);
        }
    }

    #[test]
    fn player_default_loadout_has_only_jump() {
        let skills = Skills::player_default();
        assert_eq!(skills.loadout.get(ActionSlot::Slot1), Some(SkillId::Jump));
        assert_eq!(skills.loadout.iter().count(), 1);
    }

    #[test]
    fn skill_id_codes_roundtrip() {
        for skill in SkillId::ALL {
            assert_eq!(SkillId::from_code(skill.code()), Some(skill));
        }
        assert_eq!(SkillId::from_code(255), None);
    }
}
