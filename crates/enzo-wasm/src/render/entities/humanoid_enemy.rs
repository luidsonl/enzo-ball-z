//! Rendering for humanoid enemies/variants based on Enzo/Valentina rigs.
//!
//! Uses entity-level `visual_character` and `visual_profile` so enemies can have
//! varied appearances and the same data can be replicated in multiplayer.

use enzo_core::entities::PlayableCharacter;
use enzo_core::snapshot::EntitySnapshot;
use macroquad::prelude::*;

use crate::sprites::Sprites;

pub fn draw(sprites: &Sprites, entity: &EntitySnapshot, pos: Vec2, time: f32) {
    let Some(character) = entity.visual_character else {
        return;
    };
    let size = vec2(entity.size.x, entity.size.y);
    let foot = vec2(pos.x + size.x * 0.5, pos.y + size.y);
    let anim = entity.animation;

    let blink = entity.iframes > 0.0 && (time * 24.0) as i32 % 2 == 0 && !anim.is_dead();
    let tint = if blink {
        Color::from_rgba(255, 255, 255, 90)
    } else if anim.is_dead() {
        Color::from_rgba(220, 220, 240, 180)
    } else {
        WHITE
    };

    let flip = entity.facing < 0;
    let clip = clip_name(entity);
    let profile = entity.visual_profile;
    let dead = anim.is_dead();
    let seed = entity.id.0;
    match character {
        PlayableCharacter::Valentina => {
            let _ = sprites.draw_valentina_rig(
                clip,
                time,
                foot,
                flip,
                tint,
                profile,
                dead,
                entity.iframes,
                seed,
                0.0,
            );
        }
        PlayableCharacter::Enzo => {
            let _ = sprites.draw_enzo_rig(
                clip,
                time,
                foot,
                flip,
                tint,
                profile,
                dead,
                entity.iframes,
                seed,
                0.0,
            );
        }
    }
}

fn clip_name(entity: &EntitySnapshot) -> &'static str {
    use enzo_core::entities::{ActionPose, LocomotionPose, SixSevenHand};
    let anim = entity.animation;
    let swimming = anim.pose == LocomotionPose::Swim;
    let moving = entity.vel.x.abs() > 8.0 || entity.vel.y.abs() > 8.0;

    if swimming {
        // Use normal action sprites underwater; only movement uses swim clips.
        if anim.action != ActionPose::None {
            return anim.clip_name();
        }
        return if moving { "swim" } else { "swim_idle" };
    }

    if matches!(anim.pose, LocomotionPose::Crouch | LocomotionPose::Crawl) {
        if let ActionPose::SixSeven(hand) = anim.action {
            return match hand {
                SixSevenHand::A => "crouch_sixseven_a",
                SixSevenHand::B => "crouch_sixseven_b",
            };
        }
    }

    anim.clip_name()
}
