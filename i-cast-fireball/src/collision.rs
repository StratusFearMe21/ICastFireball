use avian3d::prelude::*;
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
            let extents = collider.shape().as_cuboid().unwrap().half_extents;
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
