use avian3d::{
    parry::{
        math::Pose,
        query::{ShapeCastOptions, cast_shapes},
        shape::Ball,
    },
    prelude::*,
};
use bevy::prelude::*;

#[derive(Component)]
pub struct Wall(pub usize);

pub type Walls<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Position,
        &'static Rotation,
        &'static Collider,
        &'static Wall,
    ),
>;

pub fn sphere_radius(collider: &Collider) -> f32 {
    collider.shape().as_ball().unwrap().radius
}

pub fn spheres_overlap(a: Vec3, a_radius: f32, b: Vec3, b_radius: f32) -> bool {
    a.distance_squared(b) < (a_radius + b_radius).powi(2)
}

pub fn wall_contact(
    walls: &Walls,
    center: Vec3,
    radius: f32,
    ignore: Option<Entity>,
) -> Option<(Entity, Vec3)> {
    walls
        .iter()
        .filter(|(entity, ..)| Some(*entity) != ignore)
        .filter_map(|(entity, pos, rotation, collider, order)| {
            let Some(cuboid) = collider.shape().as_cuboid() else {
                let (surface, inside) = collider.project_point(*pos, *rotation, center, false);
                let offset = center - surface;
                return (inside || offset.length_squared() <= radius * radius).then(|| {
                    let normal = if inside { -offset } else { offset }.normalize_or_zero();
                    (order.0, entity, normal)
                });
            };
            let extents = cuboid.half_extents;
            let offset = center - pos.0;
            if offset.length_squared() > extents.length_squared() + radius * radius {
                return None;
            }
            let local = rotation.0.inverse() * offset;
            // Java tests only the three face axes, then picks the closest face by scaled distance.
            if local.abs().cmpgt(extents + Vec3::splat(radius)).any() {
                return None;
            }
            let scaled = local / extents;
            let mut best = f32::NEG_INFINITY;
            let mut normal = Vec3::ZERO;
            for axis in [
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                Vec3::NEG_X,
                Vec3::NEG_Y,
                Vec3::NEG_Z,
            ] {
                let distance = scaled.dot(axis);
                if distance > best {
                    best = distance;
                    normal = axis;
                }
            }
            Some((order.0, entity, rotation.0 * normal))
        })
        .min_by_key(|&(order, ..)| order)
        .map(|(_, entity, normal)| (entity, normal))
}

/// Sweep the wizard's sphere, advancing to the first contact before sliding.
pub fn slide_against_walls(
    walls: &Walls,
    mut center: Vec3,
    radius: f32,
    mut movement: Vec3,
) -> (Vec3, bool) {
    const SKIN: f32 = 0.001;
    let ball = Ball::new(radius);
    let options = ShapeCastOptions {
        max_time_of_impact: 1.0,
        stop_at_penetration: false,
        ..default()
    };
    let mut hit_wall = false;
    for _ in 0..4 {
        let length = movement.length();
        if length <= 1e-6 {
            break;
        }
        let end = center + movement;
        let sweep =
            ColliderAabb::from_min_max(center.min(end), center.max(end)).grow(Vec3::splat(radius));
        let origin = Pose::from_translation(center);
        let first = walls
            .iter()
            .filter_map(|(_, pos, rotation, collider, index)| {
                if !sweep.intersects(&collider.aabb(pos.0, *rotation)) {
                    return None;
                }
                let wall_pose = Pose::from_parts(pos.0, rotation.0);
                let hit = cast_shapes(
                    &wall_pose,
                    Vec3::ZERO,
                    collider.shape_scaled().as_ref(),
                    &origin,
                    movement,
                    &ball,
                    options,
                )
                .ok()??;
                let impact_center = center + movement * hit.time_of_impact;
                let (nearest, inside) =
                    collider.project_point(*pos, *rotation, impact_center, false);
                let offset = if inside {
                    nearest - impact_center
                } else {
                    impact_center - nearest
                };
                let normal = offset
                    .try_normalize()
                    .unwrap_or(wall_pose.rotation * hit.normal1);
                (movement.dot(normal) < -1e-6).then_some((hit.time_of_impact, index.0, normal))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let Some((fraction, _, normal)) = first else {
            center = end;
            break;
        };

        // Leave a small gap so the next sweep can move along the wall.
        let advance = (fraction - SKIN / length).max(0.0);
        center += movement * advance;
        movement *= 1.0 - advance;
        movement -= normal * movement.dot(normal);
        hit_wall |= normal.xz().length_squared() > 1e-6;
    }
    (center, hit_wall)
}

pub fn sees_player(walls: &Walls, origin: Vec3, eye: Vec3, body: Vec3, player: &Collider) -> bool {
    let Ok(direction) = Dir3::new(eye - origin) else {
        return false;
    };
    let Some((distance, _)) = player.cast_ray(
        body,
        Rotation::default(),
        origin,
        *direction,
        f32::MAX,
        false,
    ) else {
        return false;
    };
    !walls.iter().any(|(_, pos, rot, collider, _)| {
        collider
            .cast_ray(pos.0, *rot, origin, *direction, distance, false)
            .is_some()
    })
}
