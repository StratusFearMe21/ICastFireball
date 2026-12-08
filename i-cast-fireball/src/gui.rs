mod muffin;

use std::{mem, sync::Arc};

use bevy::{
    camera::{ComputedCameraValues, RenderTargetInfo},
    prelude::*,
    time::Real,
    window::PrimaryWindow,
};
use bevy_egui::{
    EguiContexts, EguiGlobalSettings, EguiOutput, EguiPlugin, EguiPostUpdateSet, EguiPreUpdateSet,
    EguiPrimaryContextPass, EguiRenderOutput, PrimaryEguiContext, egui,
};
use bevy_ratatui::{
    WindowedContext,
    windowed::{WindowedOverlay, WindowedPresent, WindowedSystems, glow},
};
use egui_glow::Painter;
use muffin::{MuffinHandle, MuffinLoader, MuffinModel, MuffinPreview};

use crate::{
    scene::{Overlay, Scene, SpeedrunTimer},
    terminal::{RenderSettings, Resolution},
    touch::TouchMode,
};

pub(super) struct TerminalEguiPlugin;

impl Plugin for TerminalEguiPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(EguiGlobalSettings {
            auto_create_primary_context: false,
            ..default()
        })
        .add_plugins(EguiPlugin::default())
        .init_asset::<MuffinModel>()
        .init_asset_loader::<MuffinLoader>()
        .init_resource::<MuffinHandle>()
        .init_schedule(EguiPrimaryContextPass)
        .add_systems(
            EguiPrimaryContextPass,
            (
                pause_menu.run_if(in_state(Overlay::Pause)),
                tutorial_window,
                enhancements_window.run_if(in_state(Overlay::Enhancements)),
                draw_speedrun_timer,
            ),
        )
        .add_systems(
            PreUpdate,
            sync_target
                .after(WindowedSystems)
                .before(EguiPreUpdateSet::InitContexts),
        )
        .add_systems(
            PostUpdate,
            queue_output
                .after(EguiPostUpdateSet::ProcessOutput)
                .before(WindowedPresent),
        );
    }
}

fn pause_menu(
    mut contexts: EguiContexts,
    current: Res<State<Overlay>>,
    models: Res<Assets<MuffinModel>>,
    muffin: Res<MuffinHandle>,
    mut preview: Local<MuffinPreview>,
    mut overlay: ResMut<NextState<Overlay>>,
    mut scene: ResMut<NextState<Scene>>,
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))] mut exit: MessageWriter<
        AppExit,
    >,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let opening = current.is_changed();
    let available_height = ctx.content_rect().height();
    let preview_size = (available_height * 0.23).clamp(76.0, 148.0);
    let controls = |ui: &mut egui::Ui| {
        ui.heading(egui::RichText::new("Paused").monospace().size(24.0));
        ui.add_space(10.0);
        ui.style_mut().override_font_id = Some(egui::FontId::monospace(15.0));
        ui.spacing_mut().item_spacing.y = 8.0;
        let size = [220.0, 38.0];
        if ui.add_sized(size, egui::Button::new("Resume")).clicked() {
            overlay.set(Overlay::Closed);
        }
        if ui.add_sized(size, egui::Button::new("Tutorial")).clicked() {
            overlay.set(Overlay::Tutorial { from_pause: true });
        }
        if ui
            .add_sized(size, egui::Button::new("Enhancements"))
            .clicked()
        {
            overlay.set(Overlay::Enhancements);
        }
        if ui
            .add_sized(size, egui::Button::new("Return to Title"))
            .clicked()
        {
            scene.set(Scene::Title);
            overlay.set(Overlay::Closed);
        }
        #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
        if ui.add_sized(size, egui::Button::new("Quit Game")).clicked() {
            exit.write(AppExit::Success);
        }
    };
    egui::Modal::new(egui::Id::new("pause_menu"))
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            ui.set_max_height((available_height - 16.0).max(1.0));
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    preview.show(ui, models.get(&muffin.0), preview_size, opening);
                    ui.add_space(12.0);
                    egui::Frame::popup(ui.style())
                        .inner_margin(20)
                        .show(ui, |ui| {
                            ui.vertical_centered(controls);
                        });
                });
            });
        });
    Ok(())
}

fn tutorial_window(
    mut contexts: EguiContexts,
    current: Res<State<Overlay>>,
    mut overlay: ResMut<NextState<Overlay>>,
    touch: Res<TouchMode>,
) -> Result {
    let Overlay::Tutorial { from_pause } = *current.get() else {
        return Ok(());
    };
    let ctx = contexts.ctx_mut()?;
    let area = ctx.content_rect();
    let width = (area.width() - 56.0).clamp(1.0, 560.0);
    let compact = touch.0 && area.height() < 460.0;
    let margin = if compact { 12 } else { 20 };
    let row_spacing = if compact { 4.0 } else { 8.0 };
    let controls = if touch.0 {
        [
            ("Joystick", "Drag the circle on the left to move."),
            ("Swipe", "Drag across the game view to turn and aim."),
            ("Cast", "Hold to cast firebolts while on the ground."),
            ("Jump", "Jump in your movement direction to dodge."),
            ("Eat", "Eat a held muffin to restore full health."),
            ("Open", "Open the archway when close to it in the gallery."),
            ("Pause", "Pause the game and open the menu."),
        ]
    } else {
        [
            ("W / A / S / D", "Move forward, left, backward, or right."),
            (
                "Mouse / Arrow keys",
                "Turn left or right to aim. Click in the game to grab the mouse.",
            ),
            (
                "F / Left mouse button",
                "Hold to cast firebolts while on the ground.",
            ),
            ("Space", "Jump in your movement direction to dodge."),
            (
                "R / Right mouse button",
                "Eat a held muffin to restore full health.",
            ),
            ("E", "Open the archway when close to it in the gallery."),
            ("Enter", "Start, continue, or revive after defeat."),
        ]
    };

    let mut open = true;
    let title = egui::RichText::new("Tutorial").monospace().size(20.0);
    let window = egui::Window::new(title)
        .frame(egui::Frame::window(&ctx.global_style()).inner_margin(margin))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(width)
        .collapsible(false)
        .resizable(false)
        .vscroll(true);
    let window = if touch.0 {
        window.default_height((area.height() - 40.0).clamp(1.0, 560.0))
    } else {
        window
    };
    let back = window.open(&mut open).show(ctx, |ui| {
        ui.style_mut().override_font_id = Some(egui::FontId::proportional(15.0));
        ui.label("Clear the goblins from both castle floors and reclaim your muffins.");
        ui.add_space(12.0);
        egui::Grid::new("tutorial_controls")
            .num_columns(2)
            .max_col_width(ui.available_width() * 0.6)
            .spacing([16.0, row_spacing])
            .show(ui, |ui| {
                for (key, instruction) in controls {
                    ui.label(key);
                    ui.label(instruction);
                    ui.end_row();
                }
            });

        ui.add_space(12.0);
        ui.label(
            "One goblin on each floor drops a muffin. Walk over it to pick it up.\n\
                      Muffins disappear quickly. You cast half as fast while holding one.",
        );
        ui.add_space(12.0);
        let label = if from_pause {
            "Back to Pause Menu"
        } else {
            "Resume"
        };
        let height = if touch.0 { 46.0 } else { 32.0 };
        ui.add_sized([156.0, height], egui::Button::new(label))
            .clicked()
    });
    if !open || back.is_some_and(|response| response.inner == Some(true)) {
        overlay.set(Overlay::after_tutorial(from_pause));
    }
    Ok(())
}

fn enhancements_window(
    mut contexts: EguiContexts,
    mut settings: ResMut<RenderSettings>,
    mut overlay: ResMut<NextState<Overlay>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let width = (ctx.content_rect().width() - 24.0).clamp(1.0, 250.0);
    let mut open = true;
    let title = egui::RichText::new("Enhancements").monospace().size(20.0);
    let back = egui::Window::new(title)
        .frame(egui::Frame::window(&ctx.global_style()).inner_margin(20))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(width)
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.checkbox(&mut settings.better_characters, "Better Characters");
            ui.checkbox(&mut settings.speedrun_timer, "Speedrun Timer");
            ui.label("Resolution");
            ui.horizontal_wrapped(|ui| {
                for (resolution, label) in Resolution::OPTIONS {
                    ui.selectable_value(&mut settings.resolution, resolution, label);
                }
            });
            ui.add_space(12.0);
            ui.add_sized([156.0, 32.0], egui::Button::new("Back to Pause Menu"))
                .on_hover_text("Esc")
                .clicked()
        });
    if !open || back.is_some_and(|response| response.inner == Some(true)) {
        overlay.set(Overlay::Pause);
    }
    Ok(())
}

fn draw_speedrun_timer(
    mut contexts: EguiContexts,
    settings: Res<RenderSettings>,
    speedrun: Res<SpeedrunTimer>,
    time: Res<Time<Real>>,
    touch: Res<TouchMode>,
) -> Result {
    if !settings.speedrun_timer {
        return Ok(());
    }
    let Some(elapsed) = speedrun.elapsed(time.elapsed()) else {
        return Ok(());
    };
    let seconds = elapsed.as_secs();
    let text = format!(
        "{:02}:{:02}:{:02}.{:03}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        elapsed.subsec_millis(),
    );
    let ctx = contexts.ctx_mut()?;
    let painter = ctx.layer_painter(egui::LayerId::background());
    let galley = painter.layout_no_wrap(text, egui::FontId::monospace(16.0), egui::Color32::WHITE);
    let area = ctx.content_rect();
    let (anchor, alignment) = if touch.0 {
        (area.center_top(), egui::Align2::CENTER_TOP)
    } else {
        (
            area.right_top() + egui::vec2(-20.0, 0.0),
            egui::Align2::RIGHT_TOP,
        )
    };
    let rect = alignment.anchor_size(anchor + egui::vec2(0.0, 16.0), galley.size());
    painter.rect_filled(
        rect.expand2(egui::vec2(8.0, 4.0)),
        4.0,
        egui::Color32::from_black_alpha(216),
    );
    painter.galley(rect.min, galley, egui::Color32::WHITE);
    Ok(())
}

fn sync_target(
    mut commands: Commands,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    terminal: Option<NonSendMut<WindowedContext>>,
    mut cameras: Query<(Entity, &mut Camera), With<PrimaryEguiContext>>,
) -> Result {
    let existing = cameras.single_mut().ok();
    if let (Some(window), Some(mut terminal)) = (window, terminal) {
        let backend = terminal.bypass_change_detection().backend_mut();
        let physical_size = window.resolution.physical_size();
        let scale_factor = window.scale_factor();
        #[cfg(target_arch = "wasm32")]
        let scale_factor = if physical_size.x > 0 {
            physical_size.x as f32 / crate::logical_window_size(&window).x.max(1.0)
        } else {
            scale_factor
        };
        let target_info = Some(RenderTargetInfo {
            physical_size,
            scale_factor,
        });
        let has_overlay = backend.overlay::<EguiOverlay>().is_some();
        if has_overlay && let Some((_, mut camera)) = existing {
            // The terminal owns presentation, so supply the sizing normally set by Bevy's renderer.
            camera.computed.target_info = target_info;
            return Ok(());
        }

        if !has_overlay {
            backend.set_overlay(EguiOverlay::default())?;
        }
        // A new GL context needs a new egui context so its textures are uploaded in full.
        commands.spawn((
            Camera {
                computed: ComputedCameraValues {
                    target_info,
                    ..default()
                },
                ..default()
            },
            PrimaryEguiContext,
        ));
    }
    if let Some((entity, _)) = existing {
        commands.entity(entity).despawn();
    }
    Ok(())
}

fn queue_output(
    terminal: Option<NonSendMut<WindowedContext>>,
    mut output: Query<(&mut EguiRenderOutput, &EguiOutput), With<PrimaryEguiContext>>,
) {
    let Ok((mut render, output)) = output.single_mut() else {
        return;
    };
    if let Some(mut terminal) = terminal
        && let Some(overlay) = terminal
            .bypass_change_detection()
            .backend_mut()
            .overlay_mut::<EguiOverlay>()
    {
        overlay.paint_jobs = mem::take(&mut render.paint_jobs);
        overlay
            .textures_delta
            .append(mem::take(&mut render.textures_delta));
        overlay.pixels_per_point = output.pixels_per_point;
    } else {
        render.textures_delta.clear();
    }
}

#[derive(Default)]
struct EguiOverlay {
    painter: Option<Painter>,
    paint_jobs: Vec<egui::ClippedPrimitive>,
    textures_delta: egui::TexturesDelta,
    pixels_per_point: f32,
}

impl WindowedOverlay for EguiOverlay {
    fn paint(&mut self, gl: &Arc<glow::Context>, size: [u32; 2]) -> Result {
        if self.paint_jobs.is_empty() && self.textures_delta.is_empty() {
            return Ok(());
        }
        let painter = match self.painter.as_mut() {
            Some(painter) => painter,
            None => self
                .painter
                .insert(Painter::new(Arc::clone(gl), "", None, false)?),
        };
        painter.paint_and_update_textures(
            size,
            self.pixels_per_point,
            &self.paint_jobs,
            &mut self.textures_delta,
        );
        Ok(())
    }

    fn destroy(&mut self) {
        if let Some(mut painter) = self.painter.take() {
            painter.destroy();
        }
    }
}

impl Drop for EguiOverlay {
    fn drop(&mut self) {
        self.textures_delta.clear();
    }
}
