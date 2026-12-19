//! AI for Betabot enemies.
//!
//! Simple deterministic behaviors. Actions are requested via `Ai` intent flags
//! (`wants_jump` / `wants_skill`) and consumed by the world step.

use crate::entities::Entity;
use crate::map::Level;
use crate::math::Vec2;
use crate::skills::SkillId;

use super::Ai;

const JUMP_MIN_TICKS: u16 = 60; // 1 second
const JUMP_MAX_TICKS: u16 = 300; // 5 seconds
const SHOOT_INTERVAL_TICKS: u16 = 60; // 1 second (guns)
const SCREAM_INTERVAL_TICKS: u16 = 300; // 5 seconds
const PUNCH_INTERVAL_TICKS: u16 = 120; // 2 seconds
const SHOOT_KEEP_DISTANCE: f32 = 220.0;
const SHOOT_TOO_CLOSE: f32 = 120.0;

const CHASE_RANGE_X: f32 = 180.0;
const CHASE_RANGE_Y: f32 = 120.0;
const LOSE_RANGE_X: f32 = 260.0;
const LOSE_RANGE_Y: f32 = 160.0;
const HOME_RADIUS: f32 = 18.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum BetabotKind {
    Jumper,
    Puncher,
    Flyer,
    Enzotella,
    Mogger,
    Screamer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum BotMode {
    Patrol,
    Chase,
    ReturnHome,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BetabotAi {
    pub kind: BetabotKind,
    pub patrol_dir: i8,
    pub action_cooldown: u16,
    pub home: Vec2,
    pub mode: BotMode,
    #[cfg_attr(feature = "serde", serde(default))]
    pub rng: u32,
    #[cfg_attr(feature = "serde", serde(default))]
    pub attack_flash: u16,
}

impl BetabotAi {
    pub fn new(kind: BetabotKind, home: Vec2) -> Self {
        let seed = (home.x.to_bits() ^ home.y.to_bits().rotate_left(13))
            ^ ((kind as u32 + 1).wrapping_mul(0x9E37_79B9));
        let mut state = Self {
            kind,
            patrol_dir: -1,
            action_cooldown: 0,
            home,
            mode: BotMode::Patrol,
            rng: if seed == 0 { 0xA5A5_1234 } else { seed },
            attack_flash: 0,
        };
        state.action_cooldown = match kind {
            BetabotKind::Jumper => state.next_jump_ticks(),
            BetabotKind::Puncher => PUNCH_INTERVAL_TICKS,
            BetabotKind::Flyer => 0,
            BetabotKind::Enzotella | BetabotKind::Mogger => SHOOT_INTERVAL_TICKS,
            BetabotKind::Screamer => SCREAM_INTERVAL_TICKS,
        };
        state
    }

    fn next_u32(&mut self) -> u32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        self.rng
    }

    fn next_jump_ticks(&mut self) -> u16 {
        let span = (JUMP_MAX_TICKS - JUMP_MIN_TICKS + 1) as u32;
        JUMP_MIN_TICKS + (self.next_u32() % span) as u16
    }
}

pub fn update(
    entity: &mut Entity,
    level: &Level,
    mut state: BetabotAi,
    player_center: Option<Vec2>,
    ai: &mut Ai,
) -> BetabotAi {
    if entity.impact.is_stunned() {
        entity.locomotion.walk.intent_x = 0;
        return state;
    }

    let my_center = entity.body.center();
    let (target, dist_to_player) = player_center
        .map(|p| (Some(p), Some(distance2d(my_center, p))))
        .unwrap_or((None, None));
    state.mode = decide_mode(state.mode, my_center, state.home, dist_to_player);

    let dir_to_target = target.map(|p| signed_dir(my_center.x, p.x));
    let dir_to_home = Some(signed_dir(my_center.x, state.home.x));

    match state.kind {
        BetabotKind::Jumper => {
            move_by_mode(entity, level, &mut state, dir_to_target, dir_to_home);
            tick_cooldown(&mut state.action_cooldown);
            if state.action_cooldown == 0 && entity.body.on_ground {
                ai.wants_jump = true;
                state.action_cooldown = state.next_jump_ticks();
            }
        }
        BetabotKind::Puncher => {
            match state.mode {
                BotMode::Chase => chase_or_patrol(entity, level, &mut state, dir_to_target),
                BotMode::ReturnHome => return_home(entity, level, &mut state),
                BotMode::Patrol => patrol_ground(entity, level, &mut state),
            }
            tick_cooldown(&mut state.action_cooldown);
            if let (Some(target), Some(dir)) = (target, dir_to_target) {
                let dx = (target.x - my_center.x).abs();
                let dy = (target.y - my_center.y).abs();
                if dir != 0
                    && dx <= 34.0
                    && dy <= 28.0
                    && state.action_cooldown == 0
                    && state.mode == BotMode::Chase
                {
                    entity.body.facing = dir;
                    ai.wants_skill = Some(SkillId::Melee);
                    state.action_cooldown = PUNCH_INTERVAL_TICKS;
                }
            }
        }
        BetabotKind::Flyer => {
            entity.skills.fly.active = true;
            let goal = match state.mode {
                BotMode::Chase => target,
                BotMode::ReturnHome => Some(Vec2::new(state.home.x, state.home.y - 24.0)),
                BotMode::Patrol => None,
            };
            if let Some(goal) = goal {
                fly_toward(entity, &mut state, goal);
            } else {
                patrol_air(entity, &mut state);
            }
        }
        BetabotKind::Enzotella | BetabotKind::Mogger => {
            match state.mode {
                BotMode::Chase => {
                    shooter_chase(entity, level, &mut state, target, dir_to_target);
                }
                BotMode::ReturnHome => return_home(entity, level, &mut state),
                BotMode::Patrol => patrol_ground(entity, level, &mut state),
            }
            tick_cooldown(&mut state.action_cooldown);
            let aimed = target.is_some_and(|t| is_aimed_at(entity, state.kind, t));
            if aimed && state.action_cooldown == 0 {
                if let Some(dir) = dir_to_target.filter(|d| *d != 0) {
                    entity.body.facing = dir;
                    state.patrol_dir = dir;
                }
                ai.wants_skill = Some(match state.kind {
                    BetabotKind::Enzotella => SkillId::EnzotellaShot,
                    BetabotKind::Mogger => SkillId::Mogging,
                    _ => SkillId::Melee,
                });
                state.action_cooldown = SHOOT_INTERVAL_TICKS;
            }
        }
        BetabotKind::Screamer => {
            match state.mode {
                BotMode::Chase => {
                    screamer_chase(entity, level, &mut state, target, dir_to_target);
                }
                BotMode::ReturnHome => return_home(entity, level, &mut state),
                BotMode::Patrol => patrol_ground(entity, level, &mut state),
            }
            tick_cooldown(&mut state.action_cooldown);
            let aimed = target.is_some_and(|t| is_aimed_at(entity, state.kind, t));
            if aimed && state.action_cooldown == 0 {
                if let Some(dir) = dir_to_target.filter(|d| *d != 0) {
                    entity.body.facing = dir;
                    state.patrol_dir = dir;
                }
                ai.wants_skill = Some(SkillId::Shout);
                state.action_cooldown = SCREAM_INTERVAL_TICKS;
            }
        }
    }

    state
}

fn decide_mode(
    current: BotMode,
    my: Vec2,
    home: Vec2,
    dist_to_player: Option<(f32, f32)>,
) -> BotMode {
    let Some((dx, dy)) = dist_to_player else {
        return if near_home(my, home) {
            BotMode::Patrol
        } else {
            BotMode::ReturnHome
        };
    };
    let in_chase = dx <= CHASE_RANGE_X && dy <= CHASE_RANGE_Y;
    let too_far = dx > LOSE_RANGE_X || dy > LOSE_RANGE_Y;
    match current {
        BotMode::Chase if too_far => BotMode::ReturnHome,
        BotMode::Chase => BotMode::Chase,
        BotMode::ReturnHome if in_chase => BotMode::Chase,
        BotMode::ReturnHome if near_home(my, home) => BotMode::Patrol,
        BotMode::ReturnHome => BotMode::ReturnHome,
        BotMode::Patrol if in_chase => BotMode::Chase,
        BotMode::Patrol => BotMode::Patrol,
    }
}

fn distance2d(a: Vec2, b: Vec2) -> (f32, f32) {
    ((a.x - b.x).abs(), (a.y - b.y).abs())
}

fn near_home(my: Vec2, home: Vec2) -> bool {
    (my.x - home.x).abs() <= HOME_RADIUS && (my.y - home.y).abs() <= 48.0
}

fn signed_dir(from_x: f32, to_x: f32) -> i8 {
    let dx = to_x - from_x;
    if dx.abs() < 4.0 {
        0
    } else if dx > 0.0 {
        1
    } else {
        -1
    }
}

fn is_aimed_at(entity: &Entity, kind: BetabotKind, target: Vec2) -> bool {
    let my = entity.body.center();
    let dx = target.x - my.x;
    let dy = (target.y - my.y).abs();
    let dir = if dx >= 0.0 { 1 } else { -1 };
    let facing_ok = entity.body.facing == dir;
    let vertical_ok = match kind {
        BetabotKind::Screamer => dy <= 72.0,
        _ => dy <= 160.0,
    };
    let max_x = match kind {
        BetabotKind::Screamer => 96.0,
        _ => 520.0,
    };
    let min_x = 8.0;
    let horizontal_ok = dx.abs() >= min_x && dx.abs() <= max_x;
    facing_ok && vertical_ok && horizontal_ok
}

fn tick_cooldown(cooldown: &mut u16) {
    if *cooldown > 0 {
        *cooldown -= 1;
    }
}

fn move_by_mode(
    entity: &mut Entity,
    level: &Level,
    state: &mut BetabotAi,
    dir_to_target: Option<i8>,
    _dir_to_home: Option<i8>,
) {
    match state.mode {
        BotMode::Chase => chase_or_patrol(entity, level, state, dir_to_target),
        BotMode::ReturnHome => return_home(entity, level, state),
        BotMode::Patrol => patrol_ground(entity, level, state),
    }
}

fn return_home(entity: &mut Entity, level: &Level, state: &mut BetabotAi) {
    let dir = signed_dir(entity.body.center().x, state.home.x);
    if dir == 0 {
        entity.locomotion.walk.intent_x = 0;
        return;
    }
    chase_or_patrol(entity, level, state, Some(dir));
}

fn shooter_chase(
    entity: &mut Entity,
    level: &Level,
    state: &mut BetabotAi,
    target: Option<Vec2>,
    _dir_to_target: Option<i8>,
) {
    let Some(target) = target else {
        entity.locomotion.walk.intent_x = 0;
        return;
    };
    let dx = target.x - entity.body.center().x;
    let abs_dx = dx.abs();
    let dir_to_player = if dx >= 0.0 { 1 } else { -1 };

    if abs_dx < SHOOT_TOO_CLOSE {
        // Too close: back away while still facing player.
        let away = -dir_to_player;
        let ahead_x = if away > 0 {
            entity.body.right() + 1.0
        } else {
            entity.body.pos.x - 1.0
        };
        let center = Vec2::new(ahead_x, entity.body.center().y);
        let below = Vec2::new(ahead_x, entity.body.bottom() + 2.0);
        let wall = level.solid_at_pos(center);
        let ledge = entity.body.on_ground && !level.standable_at_pos(below);
        if wall || ledge {
            entity.locomotion.walk.intent_x = 0;
        } else {
            entity.locomotion.walk.intent_x = away;
            state.patrol_dir = away;
        }
        entity.body.facing = dir_to_player;
    } else if abs_dx > SHOOT_KEEP_DISTANCE {
        chase_or_patrol(entity, level, state, Some(dir_to_player));
        entity.body.facing = dir_to_player;
    } else {
        entity.locomotion.walk.intent_x = 0;
        entity.body.facing = dir_to_player;
        state.patrol_dir = dir_to_player;
    }
}

fn screamer_chase(
    entity: &mut Entity,
    level: &Level,
    state: &mut BetabotAi,
    target: Option<Vec2>,
    _dir_to_target: Option<i8>,
) {
    let Some(target) = target else {
        entity.locomotion.walk.intent_x = 0;
        return;
    };
    let dx = target.x - entity.body.center().x;
    let abs_dx = dx.abs();
    let dir_to_player = if dx >= 0.0 { 1 } else { -1 };

    // Get close enough to cast shout (aim range is ~96px).
    if abs_dx > 72.0 {
        chase_or_patrol(entity, level, state, Some(dir_to_player));
        entity.body.facing = dir_to_player;
    } else {
        entity.locomotion.walk.intent_x = 0;
        entity.body.facing = dir_to_player;
        state.patrol_dir = dir_to_player;
    }
}

fn fly_toward(entity: &mut Entity, state: &mut BetabotAi, goal: Vec2) {
    let my = entity.body.center();
    let dx = goal.x - my.x;
    let dy = goal.y - my.y;
    let ix = if dx.abs() < 6.0 {
        0
    } else if dx > 0.0 {
        1
    } else {
        -1
    };
    let iy = if dy.abs() < 4.0 {
        0
    } else if dy > 0.0 {
        1
    } else {
        -1
    };
    entity.skills.fly.horizontal_intent = ix;
    entity.skills.fly.vertical_intent = iy;
    entity.locomotion.walk.intent_x = ix;
    if ix != 0 {
        entity.body.facing = ix;
        state.patrol_dir = ix;
    }
}

fn patrol_air(entity: &mut Entity, state: &mut BetabotAi) {
    // Hover around home.
    let my = entity.body.center();
    let dx = state.home.x - my.x;
    let dy = (state.home.y - 24.0) - my.y;
    if dx.abs() > 40.0 {
        state.patrol_dir = if dx > 0.0 { 1 } else { -1 };
    }
    let iy = if dy.abs() < 4.0 {
        0
    } else if dy > 0.0 {
        1
    } else {
        -1
    };
    entity.skills.fly.horizontal_intent = state.patrol_dir;
    entity.skills.fly.vertical_intent = iy;
    entity.locomotion.walk.intent_x = state.patrol_dir;
    entity.body.facing = state.patrol_dir;
}

fn patrol_ground(entity: &mut Entity, level: &Level, state: &mut BetabotAi) {
    let mut direction = if state.patrol_dir == 0 {
        -1
    } else {
        state.patrol_dir
    };
    let ahead_x = if direction > 0 {
        entity.body.right() + 1.0
    } else {
        entity.body.pos.x - 1.0
    };
    let center = Vec2::new(ahead_x, entity.body.center().y);
    let below = Vec2::new(ahead_x, entity.body.bottom() + 2.0);
    let wall = level.solid_at_pos(center);
    let ledge = entity.body.on_ground && !level.standable_at_pos(below);
    if wall || ledge {
        direction = -direction;
    }
    // Keep patrol near home.
    let dx_home = entity.body.center().x - state.home.x;
    if dx_home > 56.0 {
        direction = -1;
    }
    if dx_home < -56.0 {
        direction = 1;
    }
    entity.locomotion.walk.intent_x = direction;
    entity.body.facing = direction;
    state.patrol_dir = direction;
}

fn chase_or_patrol(
    entity: &mut Entity,
    level: &Level,
    state: &mut BetabotAi,
    dir_to_player: Option<i8>,
) {
    if let Some(dir) = dir_to_player.filter(|d| *d != 0) {
        let ahead_x = if dir > 0 {
            entity.body.right() + 1.0
        } else {
            entity.body.pos.x - 1.0
        };
        let center = Vec2::new(ahead_x, entity.body.center().y);
        let below = Vec2::new(ahead_x, entity.body.bottom() + 2.0);
        let wall = level.solid_at_pos(center);
        let ledge = entity.body.on_ground && !level.standable_at_pos(below);
        if wall || ledge {
            entity.locomotion.walk.intent_x = 0;
        } else {
            entity.locomotion.walk.intent_x = dir;
            state.patrol_dir = dir;
        }
        entity.body.facing = dir;
    } else {
        patrol_ground(entity, level, state);
    }
}
