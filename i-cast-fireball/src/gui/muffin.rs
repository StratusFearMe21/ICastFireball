mod title;

use std::{f32::consts::TAU, time::Duration};

use bevy::{
    asset::{AssetLoader, LoadContext, RenderAssetUsages, io::Reader},
    image::{CompressedImageFormats, ImageSampler, ImageType},
    math::curve::BackOutCurve,
    prelude::*,
};
use bevy_egui::egui;
use title::{PreviewTitle, TITLE};

const PREVIEW_PIXELS: usize = 192;
const PREVIEW_FPS: u64 = 45;
const FRAMES_PER_TURN: u64 = 8 * PREVIEW_FPS;
const ENTRANCE_SECONDS: f64 = 1.5;
const SECONDS_TO_APEX: f64 = 0.15;
const REBOUND_SECONDS: f64 = 0.16;
const MAX_BOUNCE_HEIGHT: f64 = 1.2;

#[derive(Resource)]
pub(super) struct MuffinHandle(pub Handle<MuffinModel>);

impl FromWorld for MuffinHandle {
    fn from_world(world: &mut World) -> Self {
        Self(world.resource::<AssetServer>().load("muffin.glb"))
    }
}

#[derive(Asset, TypePath)]
pub(super) struct MuffinModel {
    triangles: Vec<Triangle>,
    textures: Vec<Texture>,
    center: Vec3,
    radius: f32,
}

#[derive(Default, TypePath)]
pub(super) struct MuffinLoader;

impl AssetLoader for MuffinLoader {
    type Asset = MuffinModel;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _context: &mut LoadContext<'_>,
    ) -> Result<MuffinModel> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        MuffinModel::from_glb(&bytes)
    }

    fn extensions(&self) -> &[&str] {
        &["glb"]
    }
}

struct Triangle {
    points: [Vec3; 3],
    uvs: [Vec2; 3],
    normal: Vec3,
    tint: Vec3,
    texture: Option<usize>,
}

struct Texture {
    size: UVec2,
    rgb: Vec<u8>,
}

impl Texture {
    fn sample(&self, uv: Vec2) -> Vec3 {
        let limit = self.size - UVec2::ONE;
        let point =
            (uv * self.size.as_vec2() - Vec2::splat(0.5)).clamp(Vec2::ZERO, limit.as_vec2());
        let start = point.as_uvec2();
        let end = (start + UVec2::ONE).min(limit);
        let fraction = point.fract();
        let rgb = |x, y| {
            let index = ((y * self.size.x + x) * 3) as usize;
            Vec3::new(
                self.rgb[index].into(),
                self.rgb[index + 1].into(),
                self.rgb[index + 2].into(),
            )
        };
        let top = rgb(start.x, start.y).lerp(rgb(end.x, start.y), fraction.x);
        let bottom = rgb(start.x, end.y).lerp(rgb(end.x, end.y), fraction.x);
        top.lerp(bottom, fraction.y) / 255.0
    }
}

impl MuffinModel {
    fn from_glb(bytes: &[u8]) -> Result<Self> {
        let glb = gltf::Gltf::from_slice(bytes)?;
        let blob = glb.blob.as_deref().ok_or("muffin GLB has no binary data")?;
        let mut textures = Vec::new();
        for image in glb.images() {
            let gltf::image::Source::View { view, mime_type } = image.source() else {
                return Err("muffin textures must be embedded in the GLB".into());
            };
            let bytes = blob
                .get(view.offset()..view.offset() + view.length())
                .ok_or("muffin GLB has an invalid texture range")?;
            let image = Image::from_buffer(
                bytes,
                ImageType::MimeType(mime_type),
                CompressedImageFormats::empty(),
                true,
                ImageSampler::Default,
                RenderAssetUsages::MAIN_WORLD,
            )?
            .try_into_dynamic()?
            .into_rgb8();
            textures.push(Texture {
                size: UVec2::new(image.width(), image.height()),
                rgb: image.into_raw(),
            });
        }

        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        let mut triangles = Vec::new();
        for primitive in glb.meshes().flat_map(|mesh| mesh.primitives()) {
            let faces = read_triangles(primitive, blob)?;
            for point in faces.iter().flat_map(|face| face.points) {
                min = min.min(point);
                max = max.max(point);
            }
            triangles.extend(faces);
        }
        let center = (min + max) * 0.5;
        let radius = triangles
            .iter()
            .flat_map(|face| face.points)
            .map(|point| point.distance(center))
            .fold(0.0, f32::max);
        if radius <= 0.0 {
            return Err("muffin GLB has no visible geometry".into());
        }
        Ok(Self {
            triangles,
            textures,
            center,
            radius,
        })
    }

    fn render(&self, yaw: f32) -> egui::ColorImage {
        let rotation = Mat3::from_rotation_x(0.34) * Mat3::from_rotation_y(yaw);
        let scale = PREVIEW_PIXELS as f32 * 0.48 / self.radius;
        let midpoint = Vec3::new(1.0, 1.0, 0.0) * (PREVIEW_PIXELS as f32 * 0.5);
        let light = Vec3::new(-0.45, 0.75, 0.48).normalize();
        rasterize(
            &self.triangles,
            &self.textures,
            [PREVIEW_PIXELS; 2],
            |point| midpoint + (rotation * (point - self.center)) * Vec3::new(scale, -scale, scale),
            |normal| 0.72 + 0.28 * (rotation * normal).dot(light).max(0.0),
        )
    }
}

fn read_triangles(primitive: gltf::Primitive<'_>, blob: &[u8]) -> Result<Vec<Triangle>> {
    let mut triangles = Vec::new();
    let reader = primitive.reader(|buffer| (buffer.index() == 0).then_some(blob));
    let positions: Vec<_> = reader
        .read_positions()
        .ok_or("preview primitive has no positions")?
        .map(Vec3::from)
        .collect();
    let uvs: Vec<_> = reader
        .read_tex_coords(0)
        .into_iter()
        .flat_map(|coords| coords.into_f32().map(Vec2::from))
        .collect();
    let indices: Vec<_> = reader
        .read_indices()
        .ok_or("preview primitive has no triangle indices")?
        .into_u32()
        .map(|index| index as usize)
        .collect();
    let material = primitive.material().pbr_metallic_roughness();
    let texture = material
        .base_color_texture()
        .map(|info| info.texture().source().index());
    let [r, g, b, a] = material.base_color_factor();
    let color = Srgba::from(LinearRgba::new(r, g, b, a));
    let tint = Vec3::new(color.red, color.green, color.blue);
    for &[a, b, c] in indices.as_chunks::<3>().0 {
        let [Some(a_pos), Some(b_pos), Some(c_pos)] = [a, b, c].map(|i| positions.get(i)) else {
            return Err("preview GLB has an invalid vertex index".into());
        };
        let points = [*a_pos, *b_pos, *c_pos];
        triangles.push(Triangle {
            points,
            uvs: [a, b, c].map(|i| uvs.get(i).copied().unwrap_or_default()),
            normal: (points[1] - points[0])
                .cross(points[2] - points[0])
                .normalize_or_zero(),
            tint,
            texture,
        });
    }
    Ok(triangles)
}

fn rasterize(
    triangles: &[Triangle],
    textures: &[Texture],
    size: [usize; 2],
    project: impl Fn(Vec3) -> Vec3,
    shade: impl Fn(Vec3) -> f32,
) -> egui::ColorImage {
    let mut image = egui::ColorImage::filled(size, egui::Color32::TRANSPARENT);
    let mut depths = vec![f32::NEG_INFINITY; image.pixels.len()];
    let limit = Vec2::new((size[0] - 1) as f32, (size[1] - 1) as f32);
    // Rasterize the preview into an egui texture with its own depth buffer.
    for face in triangles {
        let [a, b, c] = face.points.map(&project);
        let ab = (b - a).truncate();
        let ac = (c - a).truncate();
        let area = ab.perp_dot(ac);
        if area.abs() <= f32::EPSILON {
            continue;
        }
        let start = a
            .min(b)
            .min(c)
            .truncate()
            .floor()
            .clamp(Vec2::ZERO, limit)
            .as_uvec2();
        let end = a
            .max(b)
            .max(c)
            .truncate()
            .ceil()
            .clamp(Vec2::ZERO, limit)
            .as_uvec2();
        let texture = face.texture.map(|index| &textures[index]);
        let tint = face.tint * shade(face.normal);
        for y in start.y..=end.y {
            for x in start.x..=end.x {
                let delta = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
                let u = delta.perp_dot(ac) / area;
                let v = ab.perp_dot(delta) / area;
                if u < 0.0 || v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let depth = a.z + u * (b.z - a.z) + v * (c.z - a.z);
                let pixel = y as usize * size[0] + x as usize;
                if depth <= depths[pixel] {
                    continue;
                }
                depths[pixel] = depth;
                let diffuse = texture.map_or(Vec3::ONE, |texture| {
                    let [a, b, c] = face.uvs;
                    texture.sample(a + u * (b - a) + v * (c - a))
                });
                let [r, g, b] = (diffuse * tint * 255.0)
                    .to_array()
                    .map(|value| value.round() as u8);
                image.pixels[pixel] = egui::Color32::from_rgb(r, g, b);
            }
        }
    }
    image
}

#[derive(Default)]
pub(super) struct MuffinPreview {
    texture: Option<(egui::Context, egui::TextureHandle, u64)>,
    title: Option<PreviewTitle>,
    bounce: Option<Bounce>,
    opened_at: f64,
}

impl MuffinPreview {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        model: Option<&MuffinModel>,
        size: f32,
        opening: bool,
    ) {
        let time = ui.input(|input| input.time);
        if opening {
            self.opened_at = time;
        }
        let progress = ((time - self.opened_at) / ENTRANCE_SECONDS) as f32;
        // BackOut briefly dips below zero. Start at a small positive scale to keep that motion.
        let zoom = egui::lerp(0.12..=1.0, BackOutCurve.sample_clamped(progress));
        let hop = size * 0.17;
        let slot_size = egui::vec2(size, size + hop * MAX_BOUNCE_HEIGHT as f32);
        let (slot, _) = ui.allocate_exact_size(slot_size, egui::Sense::hover());
        let (title, response) =
            ui.allocate_exact_size(egui::vec2(200.0, 41.0), egui::Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, TITLE));
        let pivot = slot.union(title).center();
        let zoom_position = |position: egui::Pos2| pivot + (position - pivot) * zoom;

        if let Some(model) = model {
            let height = self
                .bounce
                .as_ref()
                .map_or(0.0, |bounce| bounce.height(time));
            let center = egui::pos2(
                slot.center().x,
                slot.bottom() - size * 0.5 - hop * height as f32,
            );
            let rect =
                egui::Rect::from_center_size(zoom_position(center), egui::Vec2::splat(size * zoom));
            let click = ui.interact(rect, ui.id().with("bounce_muffin"), egui::Sense::click());
            click.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Bounce muffin")
            });
            if click
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                self.bounce = Some(Bounce::from_height(time, height));
            }
            ui.painter().image(
                self.texture(ui.ctx(), model, time),
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }

        if self
            .title
            .as_ref()
            .is_some_and(|title| title.context != *ui.ctx())
        {
            self.title = None;
        }
        self.title
            .get_or_insert_with(|| PreviewTitle::new(ui.ctx()))
            .paint(ui.painter(), title, time, zoom, zoom_position);
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(1.0 / PREVIEW_FPS as f64));
    }

    fn texture(&mut self, ctx: &egui::Context, model: &MuffinModel, time: f64) -> egui::TextureId {
        let frame = (time * PREVIEW_FPS as f64) as u64;
        let yaw = (frame % FRAMES_PER_TURN) as f32 * TAU / FRAMES_PER_TURN as f32;
        if let Some((context, texture, previous_frame)) = &mut self.texture
            && context == ctx
        {
            if *previous_frame != frame {
                texture.set(model.render(yaw), egui::TextureOptions::LINEAR);
                *previous_frame = frame;
            }
            return texture.id();
        }
        let texture = ctx.load_texture(
            "pause_muffin",
            model.render(yaw),
            egui::TextureOptions::LINEAR,
        );
        let id = texture.id();
        self.texture = Some((ctx.clone(), texture, frame));
        id
    }
}

struct Bounce {
    apex_at: f64,
    apex_height: f64,
}

impl Bounce {
    fn from_height(time: f64, height: f64) -> Self {
        let rise = (MAX_BOUNCE_HEIGHT - height).clamp(0.0, 1.0);
        Self {
            // With constant gravity, the time to the apex scales with the square root of the rise.
            apex_at: time + SECONDS_TO_APEX * rise.sqrt(),
            apex_height: height + rise,
        }
    }

    fn height(&self, time: f64) -> f64 {
        let since_apex = (time - self.apex_at) / SECONDS_TO_APEX;
        let landing = self.apex_height.sqrt();
        if since_apex < landing {
            return (self.apex_height - since_apex * since_apex).max(0.0);
        }
        let rebound = ((since_apex - landing) * SECONDS_TO_APEX / REBOUND_SECONDS).min(1.0);
        0.18 * 4.0 * rebound * (1.0 - rebound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicking_during_a_bounce_lifts_from_the_current_height() {
        let bounce = Bounce::from_height(0.0, 0.0);
        for time in [0.08, 0.22, 0.38] {
            let height = bounce.height(time);
            assert!(height > 0.0);

            let next = Bounce::from_height(time, height);
            assert!((next.height(time) - height).abs() < 1e-9);
            assert!(next.height(time + 0.02) > height);
            assert_eq!(next.height(time + 0.5), 0.0);
        }
    }

    #[test]
    fn repeated_clicks_keep_the_bounce_in_the_preview_slot() {
        let mut bounce = Bounce::from_height(0.0, 0.0);
        for tick in 1..30 {
            let time = f64::from(tick) * 0.02;
            bounce = Bounce::from_height(time, bounce.height(time));
            assert!(bounce.height(bounce.apex_at) <= MAX_BOUNCE_HEIGHT);
        }
    }

    #[test]
    fn supplied_muffin_renders_from_more_than_one_angle() {
        let model = MuffinModel::from_glb(include_bytes!("../../../assets/muffin.glb")).unwrap();
        let first = model.render(0.0);
        let second = model.render(TAU / 4.0);

        assert_eq!(first.pixels[0], egui::Color32::TRANSPARENT);
        assert!(first.pixels.iter().any(|pixel| pixel.a() == u8::MAX));
        assert_ne!(first.pixels, second.pixels);
    }
}
