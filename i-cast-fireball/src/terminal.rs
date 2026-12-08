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
    style::{Color, Style},
};

use crate::{
    combat::{Attack, Lifetime, Muffin},
    enemies::Enemy,
    level::Painting,
    player::{Vitals, Wizard},
    scene::{Floor, Scene, SceneClock, Tutorial},
};

const SCREEN: Rect = Rect::new(0, 0, 160, 40);
const WHITE: Color = Color::Rgb(255, 255, 255);
const WALL_COLOR: Color = Color::Rgb(204, 204, 204);
const YELLOW: Color = Color::Rgb(193, 156, 0);

pub struct TerminalPlugin;
impl Plugin for TerminalPlugin {
    fn build(&self, app: &mut App) {
        fonts::install(app);
        app.init_resource::<PictureHandles>()
            .add_systems(PreUpdate, fit_font.after(WindowedSystems))
            .add_systems(PostUpdate, draw.before(WindowedPresent));
    }
}

// Measure the backend's actual font once. Keep all 160 columns and 40 rows in view when
// the window changes size or moves between displays with different scale factors.
fn fit_font(
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    context: If<NonSend<WindowedContext>>,
    mut settings: ResMut<WindowedSettings>,
    mut cell_per_em: Local<Option<Vec2>>,
) {
    let scale = window.scale_factor();
    let metrics = *cell_per_em.get_or_insert_with(|| {
        // Alacritty rounds both cell dimensions down to whole physical pixels.
        (context.backend().cell_size() + Vec2::splat(0.5)) / (settings.font.size.as_px() * scale)
    });
    let grid = Vec2::new(SCREEN.width.into(), SCREEN.height.into());
    let available = (window.physical_size().as_vec2() / grid).floor();
    if available.min_element() < 1.0 {
        return;
    }
    let ideal = FontSize::from_px((available / metrics).min_element() / scale);
    if settings.font.size != ideal {
        settings.font.size = ideal;
    }
}

fn pixel(image: &Image, x: u32, y: u32) -> Option<Color> {
    let &[r, g, b, 255] = image.pixel_bytes(UVec3::new(x, y, 0)).ok()? else {
        return None;
    };
    Some(Color::Rgb(r, g, b))
}

// Each opaque source pixel covers two columns and one row in the Java overlay.
fn overlay(buf: &mut Buffer, image: Option<&Image>, center: Vec2) {
    let Some(image) = image else { return };
    let Some(data) = &image.data else { return };
    if !matches!(image.texture_descriptor.format.pixel_size(), Ok(4)) {
        return;
    }
    let width = image.width() as i32 * 2;
    let height = image.height() as i32;
    let left = (center.x * f32::from(SCREEN.width)) as i32 - width / 2;
    let top = (center.y * f32::from(SCREEN.height)) as i32 - height / 2;
    let first_cell = left.max(0);
    let end_cell = (left + width).min(SCREEN.width.into());
    if first_cell >= end_cell {
        return;
    }
    let first_pixel = (first_cell - left) / 2;
    let end_pixel = (end_cell - left + 1) / 2;
    let first_pair = left + first_pixel * 2;
    let byte_count = (end_pixel - first_pixel) as usize * 4;
    let level = Level::new();
    for y in top.max(0)..(top + height).min(SCREEN.height.into()) {
        let Ok(start) =
            image.pixel_data_offset(UVec3::new(first_pixel as u32, (y - top) as u32, 0))
        else {
            continue;
        };
        let bytes = &data[start..start + byte_count];
        let stride = usize::from(SCREEN.width);
        let row_start = y as usize * stride;
        let cells = &mut buf.content[row_start..row_start + stride];
        if level.is_fallback() {
            overlay_row_tail(bytes, first_pair, cells);
        } else {
            dispatch!(level, simd => overlay_row(simd, bytes, first_pair, cells));
        }
    }
}

#[inline(always)]
fn overlay_row<S: Simd>(simd: S, bytes: &[u8], mut left: i32, cells: &mut [Cell]) {
    // The alpha byte is the fourth lane of each pixel. Ignore matching RGB lanes.
    const ALPHA_LANES: u64 = 0x8888_8888_8888_8888;
    let mut chunks = bytes.chunks_exact(S::u8s::LEN);
    for chunk in &mut chunks {
        let pixels = S::u8s::from_slice(simd, chunk);
        let mut opaque = pixels.simd_eq(u8::MAX).to_bitmask() & ALPHA_LANES;
        while opaque != 0 {
            let alpha = opaque.trailing_zeros() as usize;
            let color = Color::Rgb(chunk[alpha - 3], chunk[alpha - 2], chunk[alpha - 1]);
            draw_overlay_pair(cells, left + (alpha / 4) as i32 * 2, color);
            opaque &= opaque - 1;
        }
        left += (S::u8s::LEN / 4) as i32 * 2;
    }
    overlay_row_tail(chunks.remainder(), left, cells);
}

fn overlay_row_tail(bytes: &[u8], left: i32, cells: &mut [Cell]) {
    for (x, &[r, g, b, a]) in bytes.as_chunks::<4>().0.iter().enumerate() {
        if a == u8::MAX {
            draw_overlay_pair(cells, left + x as i32 * 2, Color::Rgb(r, g, b));
        }
    }
}

fn draw_overlay_pair(cells: &mut [Cell], left: i32, color: Color) {
    let start = left.max(0) as usize;
    let end = (left + 2).min(cells.len() as i32) as usize;
    for cell in &mut cells[start..end] {
        cell.set_char('∎').set_fg(color);
    }
}

fn text_at(buf: &mut Buffer, x: u16, y: u16, text: &str) {
    for (row, line) in (y..SCREEN.height).zip(text.lines()) {
        buf.set_string(x, row, line, WHITE);
    }
}

// The original layout is authored in cells. Center the frame without stretching its glyphs.
fn present(screen: &Buffer, target: &mut Buffer) {
    let area = target.area;
    let width = SCREEN.width.min(area.width) as usize;
    let height = SCREEN.height.min(area.height) as usize;
    let x = (area.width as usize - width) / 2;
    let y = (area.height as usize - height) / 2;
    let source_x = (SCREEN.width as usize - width) / 2;
    let source_y = (SCREEN.height as usize - height) / 2;
    for row in 0..height {
        let src = (source_y + row) * SCREEN.width as usize + source_x;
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
    tutorial: Res<State<Tutorial>>,
    floor: Res<Floor>,
    elapsed: Res<SceneClock>,
) -> Result {
    render(
        &mut renderer,
        &art,
        &objects,
        *state.get(),
        *floor,
        elapsed.0,
        *tutorial.get(),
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
    tutorial: Tutorial,
) {
    let screen = &mut renderer.screen;
    screen.resize(SCREEN);
    screen.reset();
    screen.set_style(SCREEN, Style::new().fg(WALL_COLOR));
    if tutorial == Tutorial::Open {
        menus::tutorial(screen);
    } else if scene == Scene::Playing {
        world::draw(screen, art, objects, &mut renderer.world);
    } else {
        menus::draw(screen, art, scene, floor, elapsed);
    }
}

#[cfg(test)]
mod tests;
