//! Desenho do mundo: orquestração.
//!
//! Render de corpo/animação de personagens fica em [`super::entities`].
//! Render de projéteis e overlays de ataque fica em [`super::skills`].

use enzo_core::map::Level;
use enzo_core::snapshot::{EntitySnapshot, SnapshotKind, WorldSnapshot};
use macroquad::prelude::*;

use crate::camera::GameCamera;
use crate::convert::{to_rect, to_vec2};
use crate::effects::Effects;
use crate::sprites::Sprites;
use crate::tiles::TileRenderer;

use super::{entities, skills};

pub struct RenderContext<'a> {
    pub sprites: &'a Sprites,
    pub tiles: &'a mut TileRenderer,
    pub level: &'a Level,
    pub previous: &'a WorldSnapshot,
    pub current: &'a WorldSnapshot,
    pub alpha: f32,
    pub camera: &'a GameCamera,
    pub effects: &'a Effects,
    pub time: f32,
}

pub fn draw_world(ctx: &mut RenderContext) {
    let sprites = ctx.sprites;
    let previous = ctx.previous;
    let current = ctx.current;
    let alpha = ctx.alpha;
    let camera = ctx.camera;
    let time = ctx.time;

    set_camera(&camera.camera());
    let view = camera.view_rect();
    ctx.tiles
        .draw(ctx.level, view, crate::tiles::TilePass::Solid, time);

    draw_signs(ctx.level);
    draw_flag(sprites, current, time);
    draw_items(sprites, previous, current, alpha, time);
    draw_enemies(sprites, previous, current, alpha, time);
    draw_projectiles(sprites, previous, current, alpha, time);
    draw_players(sprites, previous, current, alpha, time);
    draw_effects_world(ctx.effects);
    ctx.tiles
        .draw(ctx.level, view, crate::tiles::TilePass::Water, time);

    set_default_camera();
}

fn draw_signs(level: &Level) {
    for y in 0..level.height() {
        for x in 0..level.width() {
            let tile = level.tile(x, y);
            if tile.kind() != enzo_core::map::BlockId::Sign {
                continue;
            }
            let px = x as f32 * enzo_core::map::TILE_SIZE;
            let py = y as f32 * enzo_core::map::TILE_SIZE;
            // post
            draw_rectangle(
                px + 14.0,
                py + 16.0,
                4.0,
                16.0,
                Color::from_rgba(120, 78, 40, 255),
            );
            // board
            draw_rectangle(
                px + 4.0,
                py + 6.0,
                24.0,
                14.0,
                Color::from_rgba(168, 112, 58, 255),
            );
            draw_rectangle_lines(
                px + 4.0,
                py + 6.0,
                24.0,
                14.0,
                2.0,
                Color::from_rgba(90, 55, 25, 255),
            );
        }
    }
}

fn draw_flag(sprites: &Sprites, snapshot: &WorldSnapshot, time: f32) {
    let Some(flag) = snapshot.flag else {
        return;
    };
    let flag = to_rect(flag);
    let pulse = 0.5 + 0.5 * (time * 3.0).sin();
    draw_circle(
        flag.x + 10.0,
        flag.y + 18.0,
        26.0 + pulse * 5.0,
        Color::from_rgba(246, 196, 69, 22),
    );
    // Flag visual is rendered as 2 map blocks (flag_bottom + flag_top).
    let _ = sprites;
}

fn draw_items(
    sprites: &Sprites,
    previous: &WorldSnapshot,
    current: &WorldSnapshot,
    alpha: f32,
    time: f32,
) {
    for entity in &current.entities {
        if entity.kind != SnapshotKind::Item {
            continue;
        }
        entities::items::draw(
            sprites,
            entity,
            interpolate_pos(previous, entity, alpha),
            time,
        );
    }
}

fn draw_enemies(
    sprites: &Sprites,
    previous: &WorldSnapshot,
    current: &WorldSnapshot,
    alpha: f32,
    time: f32,
) {
    for entity in &current.entities {
        if entity.kind != SnapshotKind::Enemy {
            continue;
        }
        if entity.visual_character.is_some() {
            entities::humanoid_enemy::draw(
                sprites,
                entity,
                interpolate_pos(previous, entity, alpha),
                time,
            );
        } else if is_betabot(entity) {
            entities::betabot::draw(
                sprites,
                entity,
                interpolate_pos(previous, entity, alpha),
                time,
            );
        } else {
            entities::slime::draw(
                sprites,
                entity,
                interpolate_pos(previous, entity, alpha),
                time,
            );
        }
    }
}

fn is_betabot(entity: &EntitySnapshot) -> bool {
    matches!(
        entity.enemy.as_ref().map(|e| e.species),
        Some(enzo_core::entities::EnemySpecies::BetabotJumper)
            | Some(enzo_core::entities::EnemySpecies::BetabotPuncher)
            | Some(enzo_core::entities::EnemySpecies::BetabotFlyer)
            | Some(enzo_core::entities::EnemySpecies::BetabotEnzotella)
            | Some(enzo_core::entities::EnemySpecies::BetabotMogger)
            | Some(enzo_core::entities::EnemySpecies::BetabotScreamer)
    )
}

fn draw_projectiles(
    sprites: &Sprites,
    previous: &WorldSnapshot,
    current: &WorldSnapshot,
    alpha: f32,
    time: f32,
) {
    for entity in &current.entities {
        if entity.kind != SnapshotKind::Projectile {
            continue;
        }
        skills::draw_projectile(
            sprites,
            entity,
            interpolate_pos(previous, entity, alpha),
            time,
        );
    }
}

fn draw_players(
    sprites: &Sprites,
    previous: &WorldSnapshot,
    current: &WorldSnapshot,
    alpha: f32,
    time: f32,
) {
    for entity in &current.entities {
        if entity.kind != SnapshotKind::Player {
            continue;
        }
        let Some(player) = entity.player.as_ref() else {
            continue;
        };
        let pos = interpolate_pos(previous, entity, alpha);
        match player.character {
            enzo_core::entities::PlayableCharacter::Valentina => {
                entities::valentina::draw(sprites, entity, player, pos, time);
            }
            _ => {
                entities::enzo::draw(sprites, entity, player, pos, time);
            }
        }
    }
}

fn draw_effects_world(effects: &Effects) {
    for particle in &effects.particles {
        let alpha = (particle.life / particle.max_life).clamp(0.0, 1.0);
        let color = Color::new(
            particle.color.r,
            particle.color.g,
            particle.color.b,
            particle.color.a * alpha,
        );
        match particle.kind {
            crate::effects::ParticleKind::Bubble => {
                draw_circle_lines(
                    particle.pos.x,
                    particle.pos.y,
                    particle.size * 0.7,
                    1.0,
                    color,
                );
                draw_rectangle(
                    particle.pos.x - particle.size * 0.2,
                    particle.pos.y - particle.size * 0.35,
                    1.0,
                    1.0,
                    Color::new(1.0, 1.0, 1.0, 0.7 * alpha),
                );
            }
            crate::effects::ParticleKind::Splash => {
                draw_rectangle(
                    particle.pos.x - particle.size * 0.25,
                    particle.pos.y - particle.size * 0.8,
                    (particle.size * 0.5).max(1.0),
                    (particle.size * 1.6).max(2.0),
                    color,
                );
                draw_rectangle(
                    particle.pos.x - particle.size * 0.45,
                    particle.pos.y - particle.size * 0.2,
                    particle.size * 0.9,
                    (particle.size * 0.5).max(1.0),
                    Color::new(color.r, color.g, color.b, color.a * 0.75),
                );
            }
            crate::effects::ParticleKind::Square => {
                draw_rectangle(
                    particle.pos.x - particle.size * 0.5,
                    particle.pos.y - particle.size * 0.5,
                    particle.size,
                    particle.size,
                    color,
                );
            }
        }
    }

    // Floating/world texts are intentionally not drawn on canvas.
    let _ = effects;
}

pub(crate) fn interpolate_pos(
    previous: &WorldSnapshot,
    entity: &EntitySnapshot,
    alpha: f32,
) -> Vec2 {
    let Some(before) = previous.entities.iter().find(|item| item.id == entity.id) else {
        return to_vec2(entity.pos);
    };
    let delta = entity.pos - before.pos;
    if delta.length() > 220.0 {
        return to_vec2(entity.pos);
    }
    to_vec2(before.pos + delta * alpha.clamp(0.0, 1.0))
}
