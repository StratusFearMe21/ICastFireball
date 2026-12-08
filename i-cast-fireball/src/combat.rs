use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    Layer,
    audio::Cue,
    collision::{Wall, Walls, sphere_radius, spheres_overlap, wall_contact},
    enemies::{Enemy, EnemyKind, KNIGHT_HEALTH},
    level::Door,
    player::{Controls, Vitals, Wizard},
    scene::{Floor, Scene},
};

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Attack {
    Firebolt,
    Arrow,
    Slash,
}

#[derive(Component)]
pub struct Muffin;

#[derive(Component)]
pub struct Lifetime(pub Timer);

pub fn spawn_attack(commands: &mut Commands, attack: Attack, pos: Vec3, direction: Vec3) {
    let layer = match attack {
        Attack::Firebolt => Layer::Firebolt,
        Attack::Arrow | Attack::Slash => Layer::Hazard,
    };
    let slash = attack == Attack::Slash;
    commands.spawn((
        DespawnOnExit(Scene::Playing),
        attack,
        RigidBody::Static,
        Position(pos),
        LinearVelocity(direction * 15.0),
        Collider::sphere(if slash { 1.0 } else { 0.25 }),
        CollisionLayers::new(layer, LayerMask::NONE),
        Lifetime(Timer::from_seconds(
            if slash { 0.5 } else { 5.0 },
            TimerMode::Once,
        )),
    ));
}

pub fn check_player_contacts(
    mut commands: Commands,
    mut player: Query<(&Position, &Collider, &mut Wizard)>,
    attacks: Query<(Entity, &Attack, &Position, &Collider)>,
    muffins: Query<(Entity, &Position, &Collider), With<Muffin>>,
    enemies: Query<(&Position, &Collider), With<Enemy>>,
    walls: Walls,
    mut vitals: ResMut<Vitals>,
    time: Res<Time<Fixed>>,
) {
    let Ok((pos, collider, mut wizard)) = player.single_mut() else {
        return;
    };
    let now = time.elapsed_secs();
    let radius = sphere_radius(collider);
    if vitals.health <= 0.0
        || wizard.airborne()
        || now < wizard.safe_until
        || wall_contact(&walls, pos.0, radius, None).is_some()
        || enemies.iter().any(|(other, collider)| {
            spheres_overlap(pos.0, radius, other.0, sphere_radius(collider))
        })
    {
        return;
    }
    let hazard = attacks
        .iter()
        .filter_map(|(entity, attack, other, collider)| {
            (*attack != Attack::Firebolt
                && spheres_overlap(pos.0, radius, other.0, sphere_radius(collider)))
            .then_some(entity)
        });
    let pickup = muffins.iter().filter_map(|(entity, other, collider)| {
        spheres_overlap(pos.0, radius, other.0, sphere_radius(collider)).then_some(entity)
    });
    if let Some(contact) = hazard.chain(pickup).min() {
        if muffins.contains(contact) {
            vitals.muffin = true;
            wizard.hand_until = now;
            commands.entity(contact).despawn();
        } else {
            hurt_wizard(&mut commands, &mut wizard, &mut vitals, now);
        }
    }
}

pub fn advance_projectiles(
    mut commands: Commands,
    mut attacks: Query<
        (Entity, &Attack, &mut Position, &LinearVelocity, &Collider),
        (Without<Wall>, Without<Wizard>, Without<Enemy>),
    >,
    mut enemies: Query<(Entity, &mut Enemy, &Position, &Collider)>,
    mut player: Query<(&Position, &Collider, &mut Wizard)>,
    walls: Walls,
    time: Res<Time<Fixed>>,
    mut vitals: ResMut<Vitals>,
    mut next: ResMut<NextState<Scene>>,
) {
    let Ok((player_pos, player_collider, mut wizard)) = player.single_mut() else {
        return;
    };
    let now = time.elapsed_secs();
    let mut projectiles: Vec<_> = attacks
        .iter()
        .filter_map(|(entity, attack, ..)| (*attack != Attack::Slash).then_some(entity))
        .collect();
    projectiles.sort_unstable();
    for entity in projectiles {
        if vitals.health <= 0.0 {
            break;
        }
        let (_, attack, mut pos, velocity, collider) = attacks.get_mut(entity).unwrap();
        pos.0 += velocity.0 * time.delta_secs();
        let radius = sphere_radius(collider);

        // Use wall priority when a single step overlaps both cover and a target.
        if wall_contact(&walls, pos.0, radius, None).is_some() {
            commands.entity(entity).despawn();
            continue;
        }
        match attack {
            Attack::Firebolt => {
                let target = enemies
                    .iter()
                    .filter(|(_, enemy, other, collider)| {
                        (enemy.kind == EnemyKind::Knight || enemy.health > 0)
                            && spheres_overlap(pos.0, radius, other.0, sphere_radius(collider))
                    })
                    .map(|(entity, ..)| entity)
                    .min();
                if let Some(target) = target {
                    let (_, mut enemy, pos, _) = enemies.get_mut(target).unwrap();
                    hit_enemy(&mut commands, target, &mut enemy, *pos, now);
                    commands.entity(entity).despawn();
                }
            }
            Attack::Arrow => {
                if spheres_overlap(pos.0, radius, player_pos.0, sphere_radius(player_collider)) {
                    hurt_wizard(&mut commands, &mut wizard, &mut vitals, now);
                    commands.entity(entity).despawn();
                }
            }
            Attack::Slash => unreachable!(),
        }
    }
    if vitals.health <= 0.0 {
        let last_stand = enemies
            .iter()
            .any(|(_, enemy, ..)| enemy.kind == EnemyKind::Knight && enemy.health <= 0);
        next.set(if last_stand {
            Scene::Finale
        } else {
            Scene::GameOver
        });
    }
}

fn hurt_wizard(commands: &mut Commands, wizard: &mut Wizard, vitals: &mut Vitals, now: f32) {
    if !wizard.airborne() && now >= wizard.safe_until {
        vitals.health -= 0.5 + fastrand::f32();
        wizard.safe_until = now + 2.0;
        commands.trigger(Cue::Hurt);
    }
}

fn hit_enemy(commands: &mut Commands, target: Entity, enemy: &mut Enemy, pos: Position, now: f32) {
    if enemy.kind == EnemyKind::Knight {
        enemy.health -= 1;
        enemy.hurt_until = now + 0.2;
        commands.trigger(if enemy.health == KNIGHT_HEALTH / 2 {
            Cue::HalfHealth
        } else {
            Cue::KnightHit
        });
    } else if now >= enemy.hurt_until {
        enemy.health -= 1;
        enemy.hurt_until = now + 0.75;
        if enemy.health == 0 {
            commands.entity(target).despawn();
            commands.trigger(Cue::Death);
            if enemy.carrier {
                commands.spawn((
                    DespawnOnExit(Scene::Playing),
                    Muffin,
                    RigidBody::Static,
                    pos,
                    Collider::sphere(2.0),
                    CollisionLayers::new(Layer::Pickup, LayerMask::NONE),
                    Lifetime(Timer::from_seconds(12.95, TimerMode::Once)),
                ));
            }
        }
    }
}

pub fn enter_archway(
    mut input: ResMut<Controls>,
    doors: Query<(&Position, &Collider), With<Door>>,
    player: Query<(&Position, &Collider), With<Wizard>>,
    vitals: Res<Vitals>,
    mut floor: ResMut<Floor>,
    mut next: ResMut<NextState<Scene>>,
) {
    let interact = std::mem::take(&mut input.interact);
    if interact
        && vitals.health > 0.0
        && let Ok((player, player_collider)) = player.single()
        && doors.iter().any(|(door, collider)| {
            spheres_overlap(
                door.0,
                sphere_radius(collider),
                player.0,
                sphere_radius(player_collider),
            )
        })
    {
        *floor = Floor::Boss;
        next.set(Scene::Intermission);
    }
}

pub fn expire(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    mut objects: Query<(Entity, &mut Lifetime)>,
) {
    for (entity, mut life) in &mut objects {
        if life.0.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
        }
    }
}
