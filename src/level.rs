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
use bevy::{
    asset::io::AssetSourceId,
    prelude::*,
    tasks::{IoTaskPool, Task, futures::check_ready},
};
use std::path::Path;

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

#[derive(Resource, Default)]
pub(super) struct FloorLoad(LoadProgress);

#[derive(Default)]
enum LoadProgress {
    #[default]
    Idle,
    Reading(Task<Result<plan::Level, String>>),
    Ready(plan::Level),
    Failed(String),
}

impl FloorLoad {
    pub(super) fn start(&mut self, floor: Floor, server: &AssetServer) {
        let server = server.clone();
        self.0 = LoadProgress::Reading(IoTaskPool::get().spawn(async move {
            // Open the file through the platform's asset reader on every visit.
            let source = server
                .get_source(AssetSourceId::Default)
                .map_err(|error| error.to_string())?;
            let mut reader = source
                .reader()
                .read(Path::new(floor.level_path()))
                .await
                .map_err(|error| error.to_string())?;
            let mut bytes = Vec::new();
            reader
                .read_to_end(&mut bytes)
                .await
                .map_err(|error| error.to_string())?;
            let svg = std::str::from_utf8(&bytes).map_err(|error| error.to_string())?;
            plan::parse(svg)
        }));
    }

    pub(super) fn error(&self) -> Option<&str> {
        match &self.0 {
            LoadProgress::Failed(error) => Some(error),
            _ => None,
        }
    }
}

pub(super) fn request_floor(
    floor: Res<Floor>,
    server: Res<AssetServer>,
    mut load: ResMut<FloorLoad>,
) {
    load.start(*floor, &server);
}

pub(super) fn finish_floor_load(
    floor: Res<Floor>,
    mut load: ResMut<FloorLoad>,
    mut next: ResMut<NextState<Scene>>,
) {
    let LoadProgress::Reading(task) = &mut load.0 else {
        return;
    };
    match check_ready(task) {
        Some(Ok(level)) => {
            load.0 = LoadProgress::Ready(level);
            next.set(Scene::Playing);
        }
        Some(Err(error)) => {
            error!("Could not load {}: {error}", floor.level_path());
            load.0 = LoadProgress::Failed(error);
        }
        None => {}
    }
}

pub(super) fn cancel_floor_load(mut load: ResMut<FloorLoad>) {
    load.0 = LoadProgress::Idle;
}

pub(super) fn spawn_floor(mut commands: Commands, floor: Res<Floor>, mut load: ResMut<FloorLoad>) {
    let LoadProgress::Ready(level) = std::mem::take(&mut load.0) else {
        error!("Cannot start {} before its level has loaded", floor.title());
        return;
    };
    for (index, wall) in level.walls.iter().enumerate() {
        let [x, z] = wall.center;
        let [width, depth] = wall.size;
        commands.spawn((
            Wall(index),
            DespawnOnExit(Scene::Playing),
            RigidBody::Static,
            Position(Vec3::new(x, 0.0, z)),
            Rotation(Quat::from_rotation_y(-wall.angle.to_radians())),
            Collider::cuboid(width, WALL_HEIGHT, depth),
            CollisionLayers::new(Layer::Wall, LayerMask::NONE),
        ));
    }
    spawn_wizard(&mut commands, level.player());
    for (index, join) in level.joins.into_iter().enumerate() {
        commands.spawn((
            Wall(level.walls.len() + index),
            DespawnOnExit(Scene::Playing),
            RigidBody::Static,
            Position(join.position),
            join.collider,
            CollisionLayers::new(Layer::Wall, LayerMask::NONE),
        ));
    }
    if !level.goblins.is_empty() {
        let carrier = fastrand::usize(..level.goblins.len());
        for (index, &(kind, position)) in level.goblins.iter().enumerate() {
            spawn_enemy(
                &mut commands,
                kind,
                Vec2::from_array(position),
                index == carrier,
            );
        }
    }
    for (shape, image, height) in level.paintings {
        let [x, z] = shape.center;
        // Match the Java sprite's left-to-right direction along the wall.
        let across = -Vec2::from_angle(shape.angle.to_radians());
        commands.spawn((
            DespawnOnExit(Scene::Playing),
            Position(Vec3::new(x, 0.0, z)),
            Painting {
                image,
                width: shape.size[0],
                height,
                across,
            },
        ));
    }
    for ([x, z], radius) in level.doors {
        commands.spawn((
            Door,
            DespawnOnExit(Scene::Playing),
            RigidBody::Static,
            Position(Vec3::new(x, 0.0, z)),
            Collider::sphere(radius),
            Sensor,
            CollisionLayers::new(Layer::Pickup, LayerMask::NONE),
        ));
    }
    if let Some(position) = level.knight {
        spawn_enemy(
            &mut commands,
            EnemyKind::Knight,
            Vec2::from_array(position),
            false,
        );
    }
    if *floor == Floor::Boss {
        commands.trigger(Cue::Castle);
    }
}
