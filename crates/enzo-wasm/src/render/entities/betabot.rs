//! Renderização da entidade Betabot (sprite sheet por tipo).

use enzo_core::entities::EnemySpecies;
use enzo_core::snapshot::EntitySnapshot;
use macroquad::prelude::*;

use crate::sprites::{self, Sprites};

pub fn frame(entity: &EntitySnapshot, time: f32) -> usize {
    use sprites::betabot as f;
    if entity.health <= 0.0 {
        return match ((time * 8.0).floor() as usize) % 2 {
            0 => f::DYING_A,
            _ => f::DYING_B,
        };
    }
    let enemy = entity.enemy.as_ref();
    let stun = enemy.map(|e| e.stun).unwrap_or(0.0);
    if stun > 0.0 {
        return f::HURT;
    }
    let attack_flash = enemy.map(|e| e.attack_flash).unwrap_or(0.0);
    if attack_flash > 0.0 {
        return f::ATTACK_A;
    }
    let moving = entity.vel.x.abs() > 5.0 || entity.vel.y.abs() > 5.0;
    if moving {
        return match ((time * 8.0).floor() as usize) % 2 {
            0 => f::WALK_A,
            _ => f::WALK_B,
        };
    }
    match ((time * 3.0).floor() as usize) % 2 {
        0 => f::IDLE_A,
        _ => f::IDLE_B,
    }
}

pub fn draw(sprites: &Sprites, entity: &EntitySnapshot, pos: Vec2, time: f32) {
    let Some(enemy) = entity.enemy.as_ref() else {
        return;
    };
    if !matches!(
        enemy.species,
        EnemySpecies::BetabotJumper
            | EnemySpecies::BetabotPuncher
            | EnemySpecies::BetabotFlyer
            | EnemySpecies::BetabotEnzotella
            | EnemySpecies::BetabotMogger
            | EnemySpecies::BetabotScreamer
    ) {
        return;
    }

    let size = vec2(entity.size.x, entity.size.y);
    let center = pos + size * 0.5;
    let frame = frame(entity, time);
    let is_dead = entity.health <= 0.0;
    let tint = if is_dead {
        Color::from_rgba(235, 235, 245, 220)
    } else if enemy.stun > 0.0 {
        Color::from_rgba(255, 210, 210, 255)
    } else {
        WHITE
    };

    draw_ellipse(
        pos.x + size.x * 0.5,
        pos.y + size.y - 2.0,
        size.x * 0.45,
        3.0,
        0.0,
        Color::from_rgba(12, 10, 22, 70),
    );

    let draw_size = (size.x.max(size.y) * 1.25).max(24.0);
    sprites.draw_betabot(
        enemy.species,
        frame,
        Rect::new(
            center.x - draw_size * 0.5,
            pos.y + size.y - draw_size,
            draw_size,
            draw_size,
        ),
        entity.facing < 0,
        tint,
    );
}
