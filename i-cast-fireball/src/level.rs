use crate::art::Picture;
mod plan;

use crate::{
    Layer,
    audio::Cue,
    collision::Wall,
    enemies::{EnemyKind, spawn_enemy},
    player::spawn_wizard,
    scene::{Floor, Scene},
};
use avian3d::prelude::*;
use bevy::prelude::*;

#[derive(Component)]
pub struct Door;

pub const WALL_HEIGHT: f32 = 10.0;

#[derive(Component)]
pub struct Painting {
    pub image: Picture,
    pub width: f32,
    pub height: f32,
    // Along the wall, from the painting's left edge to its right.
    pub across: Vec2,
}

pub fn spawn_floor(mut commands: Commands, floor: Res<Floor>) {
    let (walls, enemies) = plan::plan(*floor);
    for (index, &(x, z, angle, width, depth)) in walls.iter().enumerate() {
        commands.spawn((
            Wall(index),
            DespawnOnExit(Scene::Playing),
            RigidBody::Static,
            Position(Vec3::new(x, 0.0, z)),
            Rotation(Quat::from_rotation_y(-angle.to_radians())),
            Collider::cuboid(width, WALL_HEIGHT, depth),
            CollisionLayers::new(Layer::Wall, LayerMask::NONE),
        ));
    }
    spawn_wizard(&mut commands);
    if !enemies.is_empty() {
        let carrier = fastrand::usize(..enemies.len());
        for (index, &(kind, x, y)) in enemies.iter().enumerate() {
            spawn_enemy(&mut commands, kind, Vec2::new(x, y), index == carrier);
        }
    }
    match *floor {
        Floor::Gallery => {
            for (x, z, image) in [
                (-25.0, 12.95, Picture::Jimbo),
                (-15.0, 12.95, Picture::Beardall),
                (-25.0, 0.05, Picture::HorseConnoisseur),
                (-15.0, 0.05, Picture::MasterSword),
                (25.0, 12.95, Picture::TacoDog),
                (15.0, 12.95, Picture::WindsorCastle),
                (25.0, 0.05, Picture::Arpeggio),
                (15.0, 0.05, Picture::AnimalWell),
                (0.0, 14.95, Picture::Archway),
            ] {
                commands.spawn((
                    DespawnOnExit(Scene::Playing),
                    Position(Vec3::new(x, 0.0, z)),
                    Painting {
                        image,
                        width: 6.0,
                        height: if x == 0.0 { 12.0 } else { 6.0 },
                        across: if z > 1.0 { Vec2::NEG_X } else { Vec2::X },
                    },
                ));
            }
            commands.spawn((
                Door,
                DespawnOnExit(Scene::Playing),
                RigidBody::Static,
                Position(Vec3::new(0.0, 0.0, 12.0)),
                Collider::sphere(4.0),
                Sensor,
                CollisionLayers::new(Layer::Pickup, LayerMask::NONE),
            ));
        }
        Floor::Boss => {
            spawn_enemy(
                &mut commands,
                EnemyKind::Knight,
                Vec2::new(0.0, 15.475),
                false,
            );
            commands.trigger(Cue::Castle);
        }
        _ => {}
    }
}
