use crate::art::Picture;
use avian3d::prelude::*;
use bevy::prelude::*;
use std::f32::consts::TAU;

use crate::{
    Layer,
    audio::Cue,
    collision::{Wall, Walls, sees_player},
    combat::{Attack, spawn_attack},
    player::{Vitals, Wizard},
    scene::Scene,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    Ranger,
    Paladin,
    Knight,
}

#[derive(Component)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub health: i32,
    pub carrier: bool,
    pub hurt_until: f32,
    pub moving: bool,
    home: Vec2,
    jump_speed: f32,
    action: Action,
}

pub const KNIGHT_HEALTH: i32 = 7;

enum Action {
    Idle,
    Windup {
        target: Vec3,
        release: f32,
    },
    Recover(f32),
    Patrol {
        destination: Vec2,
        started: f32,
        jumps: u8,
        volleys: u8,
    },
}

pub fn spawn_enemy(commands: &mut Commands, kind: EnemyKind, position: Vec2, carrier: bool) {
    let (health, radius) = match kind {
        EnemyKind::Ranger => (1, 0.75),
        EnemyKind::Paladin => (2, 0.75),
        EnemyKind::Knight => (KNIGHT_HEALTH, 2.0),
    };
    let knight = kind == EnemyKind::Knight;
    commands.spawn((
        Enemy {
            kind,
            health,
            carrier,
            hurt_until: 0.0,
            moving: false,
            home: position,
            jump_speed: 0.0,
            action: Action::Idle,
        },
        DespawnOnExit(Scene::Playing),
        Position(Vec3::new(
            position.x,
            if knight { 0.0 } else { -1.0 },
            position.y,
        )),
        RigidBody::Kinematic,
        Collider::sphere(radius),
        CollisionLayers::new(Layer::Enemy, LayerMask::NONE),
    ));
}

impl Enemy {
    pub fn image(&self, now: f32, moving: bool) -> Picture {
        match self.kind {
            EnemyKind::Paladin if self.hurt_until > now + 0.60 => Picture::PaladinHurt2,
            EnemyKind::Paladin if self.hurt_until > now => Picture::PaladinHurt1,
            EnemyKind::Paladin => match self.action {
                Action::Windup { .. } => Picture::PaladinAttack1,
                Action::Recover(_) => Picture::PaladinAttack2,
                _ if moving => [
                    Picture::PaladinWalk1,
                    Picture::PaladinWalk2,
                    Picture::PaladinWalk3,
                    Picture::PaladinWalk4,
                ][(now * 4.0) as usize % 4],
                _ => Picture::PaladinWalk1,
            },
            EnemyKind::Ranger => match self.action {
                Action::Windup { release, .. } if release - now < 0.15 => Picture::RangerAttack3,
                Action::Windup { release, .. } if release - now < 0.4 => Picture::RangerAttack2,
                _ => Picture::RangerAttack1,
            },
            EnemyKind::Knight if self.hurt_until > now => Picture::KnightHurt,
            EnemyKind::Knight => match self.action {
                Action::Patrol { jumps, volleys, .. } if jumps > volleys => Picture::KnightJump2,
                Action::Patrol { volleys, .. } if volleys > 0 => Picture::KnightJump1,
                Action::Patrol { started, .. } => {
                    // Six animation steps before the first jump, even when walking in place.
                    [Picture::KnightWalk1, Picture::KnightWalk2]
                        [((now - started) * 3.0) as usize % 2]
                }
                _ => Picture::KnightIdle,
            },
        }
    }

    fn knight_turn(&mut self, commands: &mut Commands, pos: &mut Vec3, dt: f32, now: f32) {
        if matches!(self.action, Action::Idle) {
            let mut destination = self.home;
            if fastrand::bool() {
                destination += Vec2::from_angle(fastrand::f32() * TAU) * 5.0;
            }
            self.action = Action::Patrol {
                destination,
                started: now,
                jumps: 0,
                volleys: 0,
            };
        }
        let Action::Patrol {
            destination,
            started,
            jumps,
            volleys,
        } = &mut self.action
        else {
            return;
        };
        if destination.distance_squared(pos.xz()) > 0.5 {
            *pos += (Vec3::new(destination.x, 0.0, destination.y) - *pos) * dt;
        }
        pos.y = (pos.y + (self.jump_speed - 5.0 * dt) * dt).max(0.0);
        self.jump_speed -= 10.0 * dt;

        let elapsed = now - *started;
        if *jumps < 3 && elapsed >= 2.0 + 2.0 * f32::from(*jumps) {
            // Java advances position before subtracting gravity at 30 Hz.
            self.jump_speed = 8.0 + 5.0 / 30.0;
            *jumps += 1;
        }
        if *volleys < 3 && elapsed >= 3.8 + 2.0 * f32::from(*volleys) {
            let arc = TAU + fastrand::f32();
            for i in 0..15 {
                let (z, x) = (arc * i as f32 / 15.0).sin_cos();
                spawn_attack(
                    commands,
                    Attack::Arrow,
                    *pos - Vec3::Y,
                    Vec3::new(x, 0.0, z),
                );
            }
            commands.trigger(Cue::Arrow);
            *volleys += 1;
        }
        if elapsed >= 8.0 {
            self.action = Action::Idle;
        }
    }
}

pub fn enemy_turns(
    mut commands: Commands,
    player: Query<(&Position, &Collider), (With<Wizard>, Without<Enemy>)>,
    mut enemies: Query<(&mut Enemy, &mut Position), Without<Wall>>,
    time: Res<Time<Fixed>>,
    vitals: Res<Vitals>,
    walls: Walls,
) {
    let Ok((player, collider)) = player.single() else {
        return;
    };
    if vitals.health <= 0.0 {
        return;
    }
    let player_eye = Wizard::eye_position(player.0);
    let now = time.elapsed_secs();
    for (mut enemy, mut pos) in &mut enemies {
        if enemy.kind == EnemyKind::Knight {
            enemy.knight_turn(&mut commands, &mut pos.0, time.delta_secs(), now);
            continue;
        }
        enemy.moving = false;
        // The goblin's sprite, sphere and arrow origin are one unit below its sight line.
        let sight_origin = pos.0 + Vec3::Y;
        match enemy.action {
            Action::Windup { release, target } if now >= release => match enemy.kind {
                EnemyKind::Paladin => {
                    spawn_attack(&mut commands, Attack::Slash, target, Vec3::ZERO);
                    commands.trigger(Cue::Slash);
                    enemy.action = Action::Recover(now + 0.5);
                }
                EnemyKind::Ranger => {
                    spawn_attack(
                        &mut commands,
                        Attack::Arrow,
                        pos.0,
                        (target - sight_origin).normalize_or_zero(),
                    );
                    commands.trigger(Cue::Arrow);
                    enemy.action = Action::Idle;
                }
                EnemyKind::Knight => unreachable!(),
            },
            Action::Recover(end) if now >= end => enemy.action = Action::Idle,
            Action::Idle if now >= enemy.hurt_until => {
                let offset = player_eye - sight_origin;
                if enemy.kind == EnemyKind::Paladin {
                    if offset.length_squared() >= 4.0
                        && sees_player(&walls, sight_origin, player_eye, player.0, collider)
                    {
                        pos.0 += offset * (0.5 * time.delta_secs());
                        enemy.moving = true;
                    }
                    if player_eye.distance_squared(pos.0 + Vec3::Y) < 4.0 {
                        enemy.action = Action::Windup {
                            target: player_eye,
                            release: now + 0.5,
                        };
                    }
                } else if offset.length_squared() < 169.0
                    && sees_player(&walls, sight_origin, player_eye, player.0, collider)
                {
                    enemy.action = Action::Windup {
                        target: player_eye,
                        release: now + 0.9,
                    };
                }
            }
            _ => {}
        }
    }
}
