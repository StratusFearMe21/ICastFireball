//! Terminal presentation. Avian supplies one wall hit per column. The terminal projects
//! that hit and the original artwork into cells, sharing the simulation's coordinates.
mod fonts;
mod menus;
mod world;

use crate::art::{Art, PictureHandles};
use avian3d::prelude::{Position, SpatialQuery};
use bevy::{ecs::system::SystemParam, image::TextureFormatPixelInfo, prelude::*};
use bevy_ratatui::{
    WindowedContext,
    windowed::{FontSize, WindowedPresent, WindowedSettings, WindowedSystems},
};
use fearless_simd::{Level, dispatch, prelude::*};
use ratatui::{
    buffer::{Buffer, Cell},
    layout::Rect,
    style::Color,
};

use crate::{
    combat::{Attack, Lifetime, Muffin},
    enemies::Enemy,
    level::Painting,
    player::{Vitals, Wizard},
    scene::{Floor, Scene, SceneClock},
    touch::TouchMode,
};

const SCREEN: Rect = Rect::new(0, 0, 160, 40);
const WHITE: Color = Color::Rgb(255, 255, 255);
const WALL_COLOR: Color = Color::Rgb(204, 204, 204);
const YELLOW: Color = Color::Rgb(193, 156, 0);

#[derive(Resource, Default)]
pub(super) struct RenderSettings {
    pub better_characters: bool,
    pub speedrun_timer: bool,
    pub resolution: Resolution,
}

impl RenderSettings {
    fn screen(&self, scene: Scene) -> Rect {
        // Titles and cutscenes use the original character layouts for captions and artwork.
        if scene == Scene::Playing {
            let scale = self.resolution as u16;
            Rect::new(0, 0, SCREEN.width * scale, SCREEN.height * scale)
        } else {
            SCREEN
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Resolution {
    #[default]
    X1 = 1,
    X2 = 2,
    X4 = 4,
}

impl Resolution {
    pub const OPTIONS: [(Self, &'static str); 3] =
        [(Self::X1, "1×"), (Self::X2, "2×"), (Self::X4, "4×")];
}

struct Glyphs {
    pixel: char,
    shades: [char; 13],
    health_fill: char,
    health_edges: [char; 2],
}

impl Glyphs {
    const ORIGINAL: Self = Self {
        pixel: '∎',
        shades: [
            ' ', '\'', ':', '"', 'l', '1', 'X', '%', '#', '&', '0', 'W', '@',
        ],
        health_fill: '#',
        health_edges: ['/', '\\'],
    };

    const ENHANCED: Self = Self {
        pixel: '█',
        shades: [
            ' ', '░', '░', '░', '▒', '▒', '▒', '▓', '▓', '▓', '█', '█', '█',
        ],
        health_fill: '▓',
        health_edges: ['╱', '╲'],
    };
}

pub struct TerminalPlugin;
impl Plugin for TerminalPlugin {
    fn build(&self, app: &mut App) {
        fonts::install(app);
        app.init_resource::<PictureHandles>()
            .init_resource::<RenderSettings>()
            .add_systems(PreUpdate, fit_font.after(WindowedSystems))
            .add_systems(PostUpdate, draw.before(WindowedPresent));
    }
}

// Measure the font once and fit the current grid to the window's physical pixels.
fn fit_font(
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    context: If<NonSend<WindowedContext>>,
    state: Res<State<Scene>>,
    settings: Res<RenderSettings>,
    mut windowed: ResMut<WindowedSettings>,
    mut cell_per_em: Local<Option<Vec2>>,
) {
    let scale = window.scale_factor();
    let metrics = *cell_per_em.get_or_insert_with(|| {
        // Alacritty rounds both cell dimensions down to whole physical pixels.
        (context.backend().cell_size() + Vec2::splat(0.5)) / (windowed.font.size.as_px() * scale)
    });
    let screen = settings.screen(*state.get());
    let grid = Vec2::new(screen.width.into(), screen.height.into());
    let size = window.physical_size().as_vec2();
    #[cfg(target_os = "android")]
    // Leave room for the system navigation handle below the centered terminal.
    let size = size - Vec2::new(0.0, 40.0 * scale);
    let available = (size / grid).floor();
    let (pixels, cell) = if screen == SCREEN {
        ((available.max(Vec2::ONE) / metrics).min_element(), None)
    } else {
        // Whole-pixel cells are small at high resolutions. Keep their 1:2 proportions
        // and use the smallest cell even when the requested grid needs downsampling.
        let width = available.x.min((available.y * 0.5).floor()).max(1.0);
        let cell = Vec2::new(width, 2.0 * width);
        (
            ((cell + Vec2::splat(0.5)) / metrics).min_element(),
            Some(cell),
        )
    };
    let ideal = FontSize::from_px(pixels / scale);
    let offset = windowed.font.offset;
    let spacing = if let Some(cell) = cell.filter(|_| windowed.font.size == ideal) {
        // Once the backend applies the font size, correct its platform-specific rounding.
        IVec2::new(i32::from(offset.x), i32::from(offset.y))
            + (cell - context.backend().cell_size()).as_ivec2()
    } else {
        IVec2::ZERO
    };
    let [x, y] = spacing
        .to_array()
        .map(|value| value.clamp(i8::MIN.into(), i8::MAX.into()) as i8);
    if windowed.font.size != ideal || [offset.x, offset.y] != [x, y] {
        windowed.font.size = ideal;
        windowed.font.offset.x = x;
        windowed.font.offset.y = y;
    }
}

fn pixel(image: &Image, x: u32, y: u32) -> Option<Color> {
    let &[r, g, b, 255] = image.pixel_bytes(UVec3::new(x, y, 0)).ok()? else {
        return None;
    };
    Some(Color::Rgb(r, g, b))
}

// Scale the original two-column, one-row image pixels with the view.
fn overlay(buf: &mut Buffer, image: Option<&Image>, center: Vec2, glyph: char) {
    let Some(image) = image else { return };
    let Some(data) = &image.data else { return };
    if !matches!(image.texture_descriptor.format.pixel_size(), Ok(4)) {
        return;
    }
    let scale = i32::from(buf.area.width / SCREEN.width);
    let pixel_width = scale * 2;
    let width = image.width() as i32 * pixel_width;
    let height = image.height() as i32 * scale;
    let left = ((center.x * f32::from(SCREEN.width)) as i32 - image.width() as i32) * scale;
    let top = ((center.y * f32::from(SCREEN.height)) as i32 - image.height() as i32 / 2) * scale;
    let first_cell = left.max(0);
    let end_cell = (left + width).min(buf.area.width.into());
    if first_cell >= end_cell {
        return;
    }
    let first_pixel = (first_cell - left) / pixel_width;
    let end_pixel = (end_cell - left + pixel_width - 1) / pixel_width;
    let row_left = left + first_pixel * pixel_width;
    let byte_count = (end_pixel - first_pixel) as usize * 4;
    let level = Level::new();
    let stride = usize::from(buf.area.width);
    for y in top.max(0)..(top + height).min(buf.area.height.into()) {
        let image_y = ((y - top) / scale) as u32;
        let Ok(start) = image.pixel_data_offset(UVec3::new(first_pixel as u32, image_y, 0)) else {
            continue;
        };
        let bytes = &data[start..start + byte_count];
        let row_start = y as usize * stride;
        let cells = &mut buf.content[row_start..row_start + stride];
        if level.is_fallback() {
            overlay_row_tail(bytes, row_left, pixel_width, cells, glyph);
        } else {
            dispatch!(level, simd => overlay_row(simd, bytes, row_left, pixel_width, cells, glyph));
        }
    }
}

#[inline(always)]
fn overlay_row<S: Simd>(
    simd: S,
    bytes: &[u8],
    mut left: i32,
    pixel_width: i32,
    cells: &mut [Cell],
    glyph: char,
) {
    // The alpha byte is the fourth lane of each pixel. Ignore matching RGB lanes.
    const ALPHA_LANES: u64 = 0x8888_8888_8888_8888;
    let mut chunks = bytes.chunks_exact(S::u8s::LEN);
    for chunk in &mut chunks {
        let pixels = S::u8s::from_slice(simd, chunk);
        let mut opaque = pixels.simd_eq(u8::MAX).to_bitmask() & ALPHA_LANES;
        while opaque != 0 {
            let alpha = opaque.trailing_zeros() as usize;
            let color = Color::Rgb(chunk[alpha - 3], chunk[alpha - 2], chunk[alpha - 1]);
            draw_overlay_pixel(
                cells,
                left + (alpha / 4) as i32 * pixel_width,
                pixel_width,
                color,
                glyph,
            );
            opaque &= opaque - 1;
        }
        left += (S::u8s::LEN / 4) as i32 * pixel_width;
    }
    overlay_row_tail(chunks.remainder(), left, pixel_width, cells, glyph);
}

fn overlay_row_tail(bytes: &[u8], left: i32, pixel_width: i32, cells: &mut [Cell], glyph: char) {
    for (x, &[r, g, b, a]) in bytes.as_chunks::<4>().0.iter().enumerate() {
        if a == u8::MAX {
            draw_overlay_pixel(
                cells,
                left + x as i32 * pixel_width,
                pixel_width,
                Color::Rgb(r, g, b),
                glyph,
            );
        }
    }
}

fn draw_overlay_pixel(cells: &mut [Cell], left: i32, width: i32, color: Color, glyph: char) {
    let start = left.max(0) as usize;
    let end = (left + width).min(cells.len() as i32) as usize;
    for cell in &mut cells[start..end] {
        cell.set_char(glyph).set_fg(color);
    }
}

fn text_at(buf: &mut Buffer, x: u16, y: u16, text: &str) {
    for (row, line) in (y..SCREEN.height).zip(text.lines()) {
        buf.set_string(x, row, line, WHITE);
    }
}

fn present(screen: &Buffer, target: &mut Buffer) {
    let area = target.area;
    let source = screen.area;
    if source != SCREEN && (source.width > area.width || source.height > area.height) {
        // A terminal cell needs at least a physical pixel. Sample the full high-resolution
        // view into the visible grid when the window is too small to show every cell.
        let scale = (f32::from(area.width) / f32::from(source.width))
            .min(f32::from(area.height) / f32::from(source.height));
        let width = (f32::from(source.width) * scale).round() as usize;
        let height = (f32::from(source.height) * scale).round() as usize;
        let x = (usize::from(area.width) - width) / 2;
        let y = (usize::from(area.height) - height) / 2;
        for row in 0..height {
            let src = (2 * row + 1) * usize::from(source.height) / (2 * height)
                * usize::from(source.width);
            let dst = (y + row) * usize::from(area.width) + x;
            for column in 0..width {
                let source_column = (2 * column + 1) * usize::from(source.width) / (2 * width);
                target.content[dst + column].clone_from(&screen.content[src + source_column]);
            }
        }
        return;
    }
    let width = source.width.min(area.width) as usize;
    let height = source.height.min(area.height) as usize;
    let x = (area.width as usize - width) / 2;
    let y = (area.height as usize - height) / 2;
    let source_x = (source.width as usize - width) / 2;
    let source_y = (source.height as usize - height) / 2;
    for row in 0..height {
        let src = (source_y + row) * source.width as usize + source_x;
        let dst = (y + row) * area.width as usize + x;
        target.content[dst..dst + width].clone_from_slice(&screen.content[src..src + width]);
    }
}

#[derive(SystemParam)]
struct Objects<'w, 's> {
    spatial: SpatialQuery<'w, 's>,
    vitals: Res<'w, Vitals>,
    time: Res<'w, Time<Fixed>>,
    player: Query<'w, 's, (&'static Position, &'static Wizard)>,
    enemies: Query<'w, 's, (&'static Position, &'static Enemy)>,
    attacks: Query<'w, 's, (&'static Position, &'static Attack)>,
    muffins: Query<'w, 's, (&'static Position, &'static Lifetime), With<Muffin>>,
    paintings: Query<'w, 's, (&'static Position, &'static Painting)>,
}

#[derive(Default)]
struct Renderer {
    screen: Buffer,
    world: world::WorldRenderer,
}

fn draw(
    // Check for the window inside the main-thread draw system. Run conditions can run on workers.
    mut terminal: If<NonSendMut<WindowedContext>>,
    mut renderer: Local<Renderer>,
    art: Art,
    objects: Objects,
    state: Res<State<Scene>>,
    floor: Res<Floor>,
    elapsed: Res<SceneClock>,
    settings: Res<RenderSettings>,
    touch: Res<TouchMode>,
) -> Result {
    render(
        &mut renderer,
        &art,
        &objects,
        *state.get(),
        *floor,
        elapsed.0,
        &settings,
        touch.0,
    );
    terminal.draw(|frame| present(&renderer.screen, frame.buffer_mut()))?;
    Ok(())
}

fn render(
    renderer: &mut Renderer,
    art: &Art,
    objects: &Objects,
    scene: Scene,
    floor: Floor,
    elapsed: f32,
    settings: &RenderSettings,
    touch: bool,
) {
    let glyphs = if settings.better_characters {
        &Glyphs::ENHANCED
    } else {
        &Glyphs::ORIGINAL
    };
    let screen = &mut renderer.screen;
    let area = settings.screen(scene);
    screen.resize(area);
    let mut empty = Cell::EMPTY;
    empty.set_fg(WALL_COLOR);
    screen.content.fill(empty);
    if scene == Scene::Playing {
        world::draw(screen, art, objects, &mut renderer.world, glyphs);
    } else {
        menus::draw(screen, art, scene, floor, elapsed, glyphs, touch);
    }
}

#[cfg(test)]
mod tests;
