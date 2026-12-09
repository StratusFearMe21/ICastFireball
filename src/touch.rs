use bevy::{
    input::{
        InputSystems,
        touch::{TouchInput, Touches},
    },
    prelude::*,
    window::PrimaryWindow,
};
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};

use crate::{
    player::Vitals,
    scene::{CREDITS_START, Floor, Overlay, Scene, SceneClock},
};

pub(super) struct TouchPlugin;

impl Plugin for TouchPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(TouchMode(is_touch_device()))
            .add_systems(
                PreUpdate,
                read_touch_controls.after(InputSystems).run_if(touch_mode),
            )
            .add_systems(
                EguiPrimaryContextPass,
                draw_controls.run_if(touch_mode.and_then(in_state(Overlay::Closed))),
            );
    }
}

#[derive(Resource, Default)]
pub(super) struct TouchMode(pub bool);

fn touch_mode(mode: Res<TouchMode>) -> bool {
    mode.0
}

fn is_touch_device() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|window| window.match_media("(pointer: coarse)").ok().flatten())
            .is_some_and(|query| query.matches())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        cfg!(target_os = "android")
    }
}

#[derive(Resource, Default)]
pub(super) struct TouchMenu {
    pub advance: bool,
    pub pause: bool,
}

#[derive(Resource, Default)]
pub(super) struct TouchControls {
    pub walk: Vec2,
    pub turn: f32,
    pub jump: bool,
    pub fire: bool,
    pub fire_tapped: bool,
    pub eat: bool,
    pub interact: bool,
}

struct Layout {
    stick: Vec2,
    radius: f32,
    cast: egui::Rect,
    jump: egui::Rect,
    eat: egui::Rect,
    open: egui::Rect,
    pause: egui::Rect,
}

impl Layout {
    fn new(size: Vec2) -> Self {
        let margin = 24.0;
        let width = 70.0;
        let height = 46.0;
        let gap = 8.0;
        let radius = (size.y * 0.16).clamp(38.0, 58.0);
        let button = |x, y| egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(width, height));
        let right = size.x - margin - width;
        let bottom = size.y - margin - height;
        Self {
            stick: Vec2::new(margin + radius, size.y - margin - radius),
            radius,
            cast: button(right, bottom),
            jump: button(right - width - gap, bottom),
            eat: button(right, bottom - height - gap),
            open: button(right - width - gap, bottom - height - gap),
            pause: button(right, margin),
        }
    }
}

pub(super) fn read_touch_controls(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    scene: Res<State<Scene>>,
    overlay: Res<State<Overlay>>,
    floor: Res<Floor>,
    vitals: Res<Vitals>,
    mut touch_events: MessageReader<TouchInput>,
    mut touches: ResMut<Touches>,
    mut controls: ResMut<TouchControls>,
) {
    *controls = TouchControls::default();
    // Bevy retains the last touch delta on frames without new touch events.
    let touch_updated = !touch_events.is_empty();
    touch_events.clear();
    let Some(window) = window.filter(|window| window.focused) else {
        touches.reset_all();
        return;
    };
    if *scene.get() != Scene::Playing || *overlay.get() != Overlay::Closed {
        return;
    }
    let layout = Layout::new(crate::logical_window_size(&window));
    let started_in = |rect: egui::Rect| {
        touches.iter_just_pressed().any(|touch| {
            let [x, y] = touch.start_position().to_array();
            rect.contains(egui::pos2(x, y))
        })
    };
    controls.jump = started_in(layout.jump);
    controls.fire_tapped = started_in(layout.cast);
    controls.eat = vitals.muffin && started_in(layout.eat);
    controls.interact = *floor == Floor::Gallery && started_in(layout.open);

    for touch in touches.iter() {
        let start = touch.start_position();
        let point = egui::pos2(start.x, start.y);
        if start.distance(layout.stick) <= layout.radius {
            let offset = (touch.position() - layout.stick) / layout.radius;
            controls.walk += Vec2::new(offset.x, -offset.y).clamp_length_max(1.0);
        } else if layout.cast.contains(point) {
            controls.fire = true;
        } else if touch_updated
            && !layout.jump.contains(point)
            && !layout.pause.contains(point)
            && !(vitals.muffin && layout.eat.contains(point))
            && !(*floor == Floor::Gallery && layout.open.contains(point))
        {
            controls.turn += (touch.delta().x * 0.45).to_radians();
        }
    }
    controls.walk = controls.walk.clamp_length_max(1.0);
}

fn draw_controls(
    mut contexts: EguiContexts,
    window: Single<&Window, With<PrimaryWindow>>,
    scene: Res<State<Scene>>,
    floor: Res<Floor>,
    clock: Res<SceneClock>,
    vitals: Res<Vitals>,
    controls: Res<TouchControls>,
    mut menu: ResMut<TouchMenu>,
    floor_load: Res<crate::level::FloorLoad>,
) -> Result {
    if matches!(scene.get(), Scene::LoadingAssets | Scene::AssetLoadFailed) {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let layout = Layout::new(crate::logical_window_size(&window));
    let zoom = ctx.zoom_factor();
    let scale_rect = |rect: egui::Rect| egui::Rect::from_min_max(rect.min / zoom, rect.max / zoom);
    let pause = scale_rect(layout.pause);
    menu.pause |= egui::Area::new(egui::Id::new("touch_pause"))
        .fixed_pos(pause.min)
        .show(ctx, |ui| {
            ui.add_sized(pause.size(), egui::Button::new("Pause"))
                .clicked()
        })
        .inner;

    if *scene.get() == Scene::Playing {
        let paint = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("touch_controls"),
        ));
        let fill = egui::Color32::from_black_alpha(180);
        let border = egui::Stroke::new(1.0, egui::Color32::GRAY);
        let center = egui::pos2(layout.stick.x, layout.stick.y) / zoom;
        let radius = layout.radius / zoom;
        let offset = egui::vec2(controls.walk.x, -controls.walk.y) * (radius * 0.65);
        paint.circle(center, radius, fill, border);
        paint.circle(
            center + offset,
            radius * 0.30,
            egui::Color32::DARK_GRAY,
            border,
        );
        let button = |rect, label, active| {
            let rect = scale_rect(rect);
            let fill = if active {
                egui::Color32::DARK_RED
            } else {
                fill
            };
            paint.rect(rect, 6.0, fill, border, egui::StrokeKind::Inside);
            paint.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(15.0),
                egui::Color32::WHITE,
            );
        };
        button(layout.cast, "Cast", controls.fire);
        button(layout.jump, "Jump", controls.jump);
        if vitals.muffin {
            button(layout.eat, "Eat", controls.eat);
        }
        if *floor == Floor::Gallery {
            button(layout.open, "Open", controls.interact);
        }
    } else {
        let label = match scene.get() {
            Scene::Title => "Start",
            Scene::Intro => "Skip Intro",
            Scene::Intermission => "Continue",
            Scene::LoadingFloor if floor_load.error().is_some() => "Retry",
            Scene::GameOver => "Revive",
            Scene::Finale if clock.0 >= CREDITS_START => "Return to Title",
            _ => return Ok(()),
        };
        menu.advance |= egui::Area::new(egui::Id::new("touch_advance"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-24.0, -24.0))
            .show(ctx, |ui| {
                ui.add_sized([144.0, 46.0], egui::Button::new(label))
                    .clicked()
            })
            .inner;
    }
    Ok(())
}
