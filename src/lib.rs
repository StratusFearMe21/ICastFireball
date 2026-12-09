mod art;
mod audio;
mod collision;
mod combat;
mod enemies;
mod gui;
mod level;
mod player;
mod scene;
mod terminal;
mod touch;

use avian3d::prelude::*;
use bevy::{
    asset::AssetMetaCheck,
    image::{CompressedImageFormats, ImageLoader},
    prelude::*,
    winit::WinitSettings,
};
use bevy_asset_loader::prelude::*;
use bevy_ratatui::RatatuiPlugins;
use iyes_progress::ProgressTracker;

#[cfg(target_os = "android")]
#[bevy_main]
fn main() {
    use bevy::android::{ANDROID_APP, android_activity::WindowManagerFlags};

    if let Some(app) = ANDROID_APP.get() {
        app.set_window_flags(
            WindowManagerFlags::KEEP_SCREEN_ON,
            WindowManagerFlags::empty(),
        );
    }
    run();
}

pub fn run() {
    let assets = AssetPlugin {
        meta_check: AssetMetaCheck::Never,
        ..default()
    };

    let mut app = App::new();
    app.add_plugins(RatatuiPlugins::Windowed.set(assets).set(WindowPlugin {
        primary_window: Some(Window {
            title: "I Cast Fireball".into(),
            resolution: (1280, 720).into(),
            #[cfg(target_arch = "wasm32")]
            canvas: Some("#terminal".into()),
            #[cfg(target_arch = "wasm32")]
            fit_canvas_to_parent: true,
            ..default()
        }),
        ..default()
    }))
    .register_asset_loader(ImageLoader::new(CompressedImageFormats::empty()))
    .insert_resource(WinitSettings::continuous())
    .add_plugins((
        gui::TerminalEguiPlugin,
        GamePlugin,
        audio::SoundPlugin,
        terminal::TerminalPlugin,
        touch::TouchPlugin,
    ));
    load_game_assets(&mut app);
    app.run();
}

fn load_game_assets(app: &mut App) {
    use scene::Scene;

    app.insert_state(Scene::LoadingAssets)
        .init_resource::<ProgressTracker<Scene>>()
        .add_loading_state(
            LoadingState::new(Scene::LoadingAssets)
                .continue_to_state(Scene::Title)
                .on_failure_continue_to_state(Scene::AssetLoadFailed)
                .load_collection::<art::PictureHandles>()
                .load_collection::<audio::SoundAssets>()
                .load_collection::<terminal::TerminalFonts>()
                .load_collection::<gui::MuffinHandle>(),
        );
}

fn logical_window_size(window: &Window) -> Vec2 {
    #[cfg(target_arch = "wasm32")]
    if let Some(canvas) = window
        .canvas
        .as_deref()
        .and_then(|selector| selector.strip_prefix('#'))
        .and_then(|id| web_sys::window()?.document()?.get_element_by_id(id))
    {
        // Touch coordinates are in CSS pixels, even when the backing buffer has a different scale.
        let size = Vec2::new(canvas.client_width() as f32, canvas.client_height() as f32);
        if size.cmpgt(Vec2::ZERO).all() {
            return size;
        }
    }
    window.size()
}

struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .insert_resource(Time::<Fixed>::from_hz(60.0))
            .init_resource::<touch::TouchMode>()
            .add_plugins((scene::ScenePlugin, player::PlayerPlugin))
            .add_systems(
                FixedUpdate,
                (
                    combat::expire,
                    combat::check_player_contacts,
                    player::control_wizard,
                    enemies::enemy_turns,
                    combat::enter_archway,
                    combat::advance_projectiles,
                )
                    .chain()
                    .run_if(in_state(scene::Scene::Playing)),
            );
    }
}

#[derive(PhysicsLayer, Default, Clone, Copy)]
enum Layer {
    #[default]
    Wall,
    Wizard,
    Enemy,
    Firebolt,
    Hazard,
    Pickup,
}

#[cfg(test)]
mod tests;
