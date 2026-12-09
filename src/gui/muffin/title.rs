use std::f32::consts::TAU;

use bevy::prelude::*;
use bevy_egui::egui;

use super::{rasterize, read_triangles};

pub(super) const TITLE: &str = "MuffinEmu";

struct Letter {
    texture: egui::TextureHandle,
    bounds: egui::Rect,
}

pub(super) struct PreviewTitle {
    pub context: egui::Context,
    letters: Vec<Letter>,
    bounds: egui::Rect,
}

impl PreviewTitle {
    pub fn new(context: &egui::Context) -> Self {
        let model =
            gltf::Gltf::from_slice(include_bytes!("muffin-emu.glb")).expect("valid MuffinEmu GLB");
        let blob = model.blob.as_deref().expect("embedded MuffinEmu geometry");
        let rotation = Mat3::from_rotation_y(-0.31) * Mat3::from_rotation_x(0.38);
        let light = Vec3::new(-0.26, 0.30, 0.92).normalize();
        let mut bounds = egui::Rect::NOTHING;
        let mut letters = Vec::new();

        // The model has one mesh per letter in reading order, with the spacing baked into
        // their vertices. Rasterize the bevels once per context and move each texture independently.
        for mesh in model.meshes() {
            let mut triangles = Vec::new();
            for primitive in mesh.primitives() {
                triangles.extend(read_triangles(primitive, blob).expect("valid MuffinEmu mesh"));
            }
            let project = |point: Vec3| rotation * point * Vec3::new(1.0, -1.0, 1.0);
            let mut min = Vec2::splat(f32::INFINITY);
            let mut max = Vec2::splat(f32::NEG_INFINITY);
            for point in triangles.iter().flat_map(|face| face.points) {
                let projected = project(point).truncate();
                min = min.min(projected);
                max = max.max(projected);
            }
            // Keep a transparent edge for linear texture sampling.
            min = min.floor() - Vec2::ONE;
            max = max.ceil() + Vec2::ONE;
            let size = (max - min)
                .as_uvec2()
                .to_array()
                .map(|value| value as usize);
            let image = rasterize(
                &triangles,
                &[],
                size,
                |point| project(point) - min.extend(0.0),
                |normal| (0.56 + 0.49 * normal.dot(light).max(0.0)).min(1.0),
            );
            let texture = context.load_texture(
                format!("muffin_emu_{}", mesh.index()),
                image,
                egui::TextureOptions::LINEAR,
            );
            let rect = egui::Rect::from_min_max(egui::pos2(min.x, min.y), egui::pos2(max.x, max.y));
            bounds = bounds.union(rect);
            letters.push(Letter {
                texture,
                bounds: rect,
            });
        }

        Self {
            context: context.clone(),
            letters,
            bounds,
        }
    }

    pub fn paint(
        &self,
        painter: &egui::Painter,
        title: egui::Rect,
        time: f64,
        zoom: f32,
        zoom_position: impl Fn(egui::Pos2) -> egui::Pos2,
    ) {
        let phase = (time % 3.8) as f32 * TAU / 3.8;
        let scale = title.width() / self.bounds.width();
        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        for (index, letter) in self.letters.iter().enumerate() {
            let wave = 3.6 * (phase + index as f32 * 0.46).sin();
            let center = title.center()
                + (letter.bounds.center() - self.bounds.center()) * scale
                + egui::vec2(0.0, wave);
            let rect = egui::Rect::from_center_size(
                zoom_position(center),
                letter.bounds.size() * (scale * zoom),
            );
            painter.image(letter.texture.id(), rect, uv, egui::Color32::WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_title_has_one_rendered_mesh_per_letter() {
        let title = PreviewTitle::new(&egui::Context::default());
        assert_eq!(title.letters.len(), TITLE.chars().count());
        for (left, right) in title.letters.iter().zip(title.letters.iter().skip(1)) {
            assert!(left.bounds.center().x < right.bounds.center().x);
        }
    }
}
