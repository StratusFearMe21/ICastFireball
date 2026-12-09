use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::{
    math::bounding::{BoundingSphere, RayCast3d},
    prelude::*,
};
use ratatui::{buffer::Buffer, style::Color};
use std::f32::consts::FRAC_PI_4;

use super::{Art, Glyphs, Objects, SCREEN, WALL_COLOR, YELLOW, overlay, pixel};
use crate::{
    Layer, art::Picture, combat::Attack, enemies::EnemyKind, level::WALL_HEIGHT, player::Wizard,
};

const FAR: f32 = 32.0;

struct Panel {
    center: Vec2,
    across: Vec2,
    size: Vec2,
    elevation: f32,
    picture: Picture,
}

impl Panel {
    // Intersect the column with the sprite's plane. All rows share this horizontal hit.
    fn slice(&self, eye: Vec2, ray: Vec2, width: u32) -> Option<(f32, u32)> {
        let offset = self.center - eye;
        let denominator = ray.perp_dot(self.across);
        if denominator.abs() < 1e-6 {
            return None;
        }
        let depth = offset.perp_dot(self.across) / denominator;
        let u = (ray * depth - offset).dot(self.across) / self.size.x + 0.5;
        if depth <= 0.0 || !(0.0..=1.0).contains(&u) {
            return None;
        }
        Some((depth, ((u * width as f32) as u32).min(width - 1)))
    }

    fn color_at(&self, image: &Image, x: u32, altitude: f32) -> Option<Color> {
        // World sprite UVs start at the bottom of the image in SpriteCollider.
        let v = (altitude - self.elevation) / self.size.y + 0.5;
        if !(0.0..=1.0).contains(&v) {
            return None;
        }
        let from_bottom = ((v * image.height() as f32) as u32).min(image.height() - 1);
        pixel(image, x, image.height() - 1 - from_bottom)
    }
}

struct View {
    eye: Vec3,
    forward: Vec2,
}

fn ray_offset(index: u16, count: u16) -> f32 {
    let fraction = f32::from(index) / f32::from(count - 1);
    ((2.0 * fraction - 1.0) * FRAC_PI_4).sin()
}

#[derive(Default)]
pub(super) struct WorldRenderer {
    columns: Vec<f32>,
    rows: Vec<f32>,
    panels: Vec<Panel>,
    projectiles: Vec<(BoundingSphere, Color)>,
    slices: Vec<(f32, u32, usize)>,
    visible_projectiles: Vec<usize>,
}

fn paint_world(
    buf: &mut Buffer,
    camera: &View,
    renderer: &mut WorldRenderer,
    art: &Art,
    spatial: &SpatialQuery,
    shades: &[char; 13],
) {
    let WorldRenderer {
        columns,
        rows,
        panels,
        projectiles,
        slices,
        visible_projectiles,
    } = renderer;
    let area = buf.area;
    if columns.len() != usize::from(area.width) || rows.len() != usize::from(area.height) {
        columns.clear();
        columns.extend((0..area.width).map(|x| ray_offset(x, area.width)));
        rows.clear();
        rows.extend((0..area.height).map(|y| -ray_offset(y, area.height)));
    }
    let mut pictures = [None; Picture::COUNT];
    for panel in panels.iter() {
        let picture = &mut pictures[panel.picture as usize];
        if picture.is_none() {
            *picture = art.get(panel.picture);
        }
    }
    let walls = SpatialQueryFilter::from_mask(Layer::Wall);
    // Camera.calculateRays applies the terminal aspect correction to the world X component.
    let aspect = f32::from(area.width) / (3.0 * f32::from(area.height));
    let across = camera.forward.perp() * Vec2::new(aspect, 1.0);
    for (x, &column) in columns.iter().enumerate() {
        let ray = camera.forward + across * column;
        let (direction, ray_length) = Dir2::new_and_length(ray).unwrap();
        let horizontal = Dir3::new_unchecked(Vec3::new(direction.x, 0.0, direction.y));
        let wall = spatial
            .cast_ray(camera.eye, horizontal, FAR, true, &walls)
            .map(|hit| hit.distance / ray_length);
        slices.clear();
        for (index, panel) in panels.iter().enumerate() {
            if let Some(image) = pictures[panel.picture as usize]
                && let Some((depth, u)) = panel.slice(camera.eye.xz(), ray, image.width())
            {
                slices.push((depth, u, index));
            }
        }
        visible_projectiles.clear();
        for (index, (sphere, _)) in projectiles.iter().enumerate() {
            let offset = sphere.center.xz() - camera.eye.xz();
            if offset.perp_dot(*direction).abs() <= sphere.radius() {
                visible_projectiles.push(index);
            }
        }
        if wall.is_none() && slices.is_empty() && visible_projectiles.is_empty() {
            continue;
        }
        for (y, &slope) in rows.iter().enumerate() {
            let length = ray_length.hypot(slope);
            let mut nearest = FAR;
            let mut color = None;
            if let Some(depth) = wall {
                let altitude = camera.eye.y + slope * depth;
                if altitude.abs() <= WALL_HEIGHT * 0.5 && depth * length <= nearest {
                    nearest = depth * length;
                    color = Some(WALL_COLOR);
                }
            }
            for &(depth, u, index) in slices.iter() {
                let panel = &panels[index];
                let distance = depth * length;
                if distance < nearest
                    && let Some(image) = pictures[panel.picture as usize]
                    && let Some(texel) = panel.color_at(image, u, camera.eye.y + slope * depth)
                {
                    nearest = distance;
                    color = Some(texel);
                }
            }
            if !visible_projectiles.is_empty() {
                let ray = RayCast3d::new(
                    camera.eye,
                    Dir3::new_unchecked(Vec3::new(ray.x, slope, ray.y) / length),
                    nearest,
                );
                for &index in visible_projectiles.iter() {
                    let (sphere, ink) = &projectiles[index];
                    if let Some(distance) = ray.sphere_intersection_at(sphere)
                        && distance < nearest
                    {
                        nearest = distance;
                        color = Some(*ink);
                    }
                }
            }
            if let Some(color) = color {
                let shade = (shades.len() as f32 - nearest / 1.35) as usize;
                buf[(x as u16, y as u16)]
                    .set_char(shades[shade.min(shades.len() - 1)])
                    .set_fg(color);
            }
        }
    }
}

pub(super) fn draw(
    buf: &mut Buffer,
    art: &Art,
    objects: &Objects,
    renderer: &mut WorldRenderer,
    glyphs: &Glyphs,
) {
    let now = objects.time.elapsed_secs();
    let Ok((pos, wizard)) = objects.player.single() else {
        return;
    };
    let camera = View {
        eye: Wizard::eye_position(pos.0),
        forward: wizard.forward().xz(),
    };
    let facing = |center: Vec2| {
        (center - camera.eye.xz())
            .perp()
            .try_normalize()
            .unwrap_or(camera.forward.perp())
    };
    let panels = &mut renderer.panels;
    panels.clear();
    for (pos, enemy) in &objects.enemies {
        let knight = enemy.kind == EnemyKind::Knight;
        panels.push(Panel {
            center: pos.0.xz(),
            across: facing(pos.0.xz()),
            size: if knight {
                Vec2::new(6.0, 12.0)
            } else {
                Vec2::new(3.0, 4.0)
            },
            elevation: pos.y,
            picture: enemy.image(now, enemy.moving),
        });
    }
    for (pos, painting) in &objects.paintings {
        panels.push(Panel {
            center: pos.0.xz(),
            across: painting.across,
            size: Vec2::new(painting.width, painting.height),
            elevation: pos.y,
            picture: painting.image,
        });
    }
    for (pos, life) in &objects.muffins {
        let age = life.0.elapsed_secs();
        let hidden = (5.0..5.75).contains(&age)
            || (8.2..8.95).contains(&age)
            || (age >= 8.95 && ((age - 8.95) * 4.0) as u32 % 2 == 1);
        if !hidden {
            panels.push(Panel {
                center: pos.0.xz(),
                across: facing(pos.0.xz()),
                size: Vec2::new(1.0, 2.0),
                elevation: pos.y,
                picture: Picture::Muffin,
            });
        }
    }
    renderer.projectiles.clear();
    renderer
        .projectiles
        .extend(objects.attacks.iter().filter_map(|(pos, attack)| {
            let color = match attack {
                Attack::Firebolt => YELLOW,
                Attack::Arrow => Color::Rgb(0x79, 0x44, 0x4a),
                Attack::Slash => return None,
            };
            Some((BoundingSphere::new(pos.0, 0.25), color))
        }));
    paint_world(
        buf,
        &camera,
        renderer,
        art,
        &objects.spatial,
        &glyphs.shades,
    );
    health_bar(buf, objects.vitals.health / 5.0, glyphs);
    let hand = match (
        objects.vitals.muffin,
        now < wizard.hand_until,
        wizard.left_hand,
    ) {
        (true, true, _) => Picture::HandsFireMuffin,
        (true, false, _) => Picture::HandsHoldMuffin,
        (_, true, true) => Picture::HandsLeftFire,
        (_, true, false) => Picture::HandsRightFire,
        _ => Picture::HandsEmpty,
    };
    overlay(buf, art.get(hand), Vec2::splat(0.5), glyphs.pixel);
}

fn health_bar(buf: &mut Buffer, health: f32, glyphs: &Glyphs) {
    let scale = buf.area.width / SCREEN.width;
    let start = (SCREEN.width - 1) / 4 * scale;
    let end = ((SCREEN.width - 1) * 3 / 4 + 1) * scale;
    let top = buf.area.height - 2 * scale;
    let [up, down] = glyphs.health_edges;
    for row in 0..scale {
        for (y, edge, left, right) in [
            (top + row, row, up, down),
            (top + scale + row, scale - 1 - row, down, up),
        ] {
            for x in start..end {
                let fraction = f32::from(x - start) / f32::from(end - start - 1);
                let (ch, color) = if fraction <= health {
                    (glyphs.health_fill, Color::Rgb(197, 15, 31))
                } else {
                    (' ', WALL_COLOR)
                };
                buf[(x, y)].set_char(ch).set_fg(color);
            }
            buf[(start - 1 - edge, y)].set_char(left).set_fg(YELLOW);
            buf[(end + edge, y)].set_char(right).set_fg(YELLOW);
        }
    }
}

#[test]
fn angled_walls_and_sprite_match_the_java_camera() {
    use super::tests::{render_app, signature};
    use bevy::ecs::system::RunSystemOnce;
    use ratatui::layout::Rect;

    let mut app = render_app();
    app.world_mut()
        .run_system_once(|art: Art, spatial: SpatialQuery| {
            let mut frame = Buffer::empty(SCREEN);
            frame.set_style(SCREEN, WALL_COLOR);
            let mut camera = View {
                eye: Vec3::new(1.5, 1.2, 10.0),
                forward: Vec2::from_angle(-42_f32.to_radians()).perp(),
            };
            let mut renderer = WorldRenderer::default();
            let shades = &Glyphs::ORIGINAL.shades;
            paint_world(&mut frame, &camera, &mut renderer, &art, &spatial, shades);
            assert_eq!(signature(&frame), 0xcc27131db271e5ee, "oblique castle wall");
            frame.reset();
            frame.set_style(SCREEN, WALL_COLOR);
            camera.forward = Vec2::Y;
            renderer.panels.push(Panel {
                center: Vec2::new(1.5, 16.0),
                across: Vec2::NEG_X,
                size: Vec2::new(3.0, 4.0),
                elevation: -1.0,
                picture: Picture::PaladinWalk1,
            });
            paint_world(&mut frame, &camera, &mut renderer, &art, &spatial, shades);
            assert_eq!(signature(&frame), 0x5d2129aefced67b7, "goblin sprite");

            let mut larger = Buffer::empty(Rect::new(0, 0, SCREEN.width * 2, SCREEN.height * 2));
            paint_world(&mut larger, &camera, &mut renderer, &art, &spatial, shades);
            assert!(
                larger
                    .content
                    .chunks_exact(2)
                    .any(|pair| pair[0] != pair[1])
            );
        })
        .unwrap();
}
