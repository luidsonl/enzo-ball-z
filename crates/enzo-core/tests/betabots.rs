use enzo_core::entities::item::ItemKind;
use enzo_core::input::{PlayerCommand, TickInput};
use enzo_core::math::Vec2;
use enzo_core::snapshot::SnapshotKind;
use enzo_core::world::World;

fn empty_world() -> World {
    World::new_sandbox("P..........\n###########\n").expect("world")
}

fn step(world: &mut World) {
    world.step(TickInput::single(PlayerCommand::default()));
}

#[test]
fn betabot_jumper_jumps_periodically() {
    let mut world = empty_world();
    let id = world
        .sandbox_spawn_enemy("betabot_jumper", Vec2::new(96.0, 32.0))
        .expect("spawn");

    // Let it settle on ground.
    for _ in 0..30 {
        step(&mut world);
    }

    let before = world
        .snapshot()
        .entities
        .iter()
        .find(|e| e.id.0 == id.0)
        .unwrap()
        .pos
        .y;
    let mut jumped = false;
    // Random 1..5 seconds (60..300 ticks). Wait long enough.
    for _ in 0..360 {
        step(&mut world);
        let snap = world.snapshot();
        let Some(e) = snap.entities.iter().find(|e| e.id.0 == id.0) else {
            break;
        };
        if e.vel.y < -100.0 || e.pos.y < before - 2.0 {
            jumped = true;
            break;
        }
    }
    assert!(jumped, "jumper should jump");
}

#[test]
fn betabot_specs_have_contact_damage_jump_vulnerability_and_drops() {
    use enzo_core::entities::EntitySpec;

    let jumper = EntitySpec::betabot_jumper(Vec2::ZERO);
    let puncher = EntitySpec::betabot_puncher(Vec2::ZERO);
    let flyer = EntitySpec::betabot_flyer(Vec2::ZERO);
    let enz = EntitySpec::betabot_enzotella(Vec2::ZERO);
    let mog = EntitySpec::betabot_mogger(Vec2::ZERO);
    let scream = EntitySpec::betabot_screamer(Vec2::ZERO);

    for spec in [&jumper, &puncher, &flyer, &enz, &mog, &scream] {
        let enemy = spec.kind.enemy().expect("enemy");
        assert!(enemy.vulnerable_to_jump_damage);
        assert!(enemy.contact_damage > 0.0);
    }

    assert_eq!(
        jumper.kind.enemy().unwrap().drop,
        Some(ItemKind::Sneakers67)
    );
    assert_eq!(
        puncher.kind.enemy().unwrap().drop,
        Some(ItemKind::SmartWatch)
    );
    assert_eq!(flyer.kind.enemy().unwrap().drop, Some(ItemKind::FlyingCape));
    assert_eq!(enz.kind.enemy().unwrap().drop, Some(ItemKind::EnzotellaGun));
    assert_eq!(mog.kind.enemy().unwrap().drop, Some(ItemKind::MoggerGun));
    assert_eq!(scream.kind.enemy().unwrap().drop, Some(ItemKind::Headphone));
}

#[test]
fn betabot_shooters_fire_projectiles_periodically_toward_player() {
    let mut world = World::new_sandbox(
        "################################\n#..............................#\n#P.............................#\n################################\n",
    )
    .expect("world");

    let _enemy = world
        .sandbox_spawn_enemy("betabot_enzotella", Vec2::new(180.0, 40.0))
        .expect("spawn");

    let mut saw_projectile = false;
    for _ in 0..700 {
        step(&mut world);
        if world
            .snapshot()
            .entities
            .iter()
            .any(|e| e.kind == SnapshotKind::Projectile)
        {
            saw_projectile = true;
            break;
        }
    }
    assert!(saw_projectile, "enzotella betabot should shoot");
}
