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
use bevy_ratatui::WindowedPlugins;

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
        // Cargo runs from the nested crate. Packaged binaries use assets/ beside the executable.
        #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
        file_path: if std::env::var_os("CARGO_MANIFEST_DIR").is_some()
            && std::env::var_os("BEVY_ASSET_ROOT").is_none()
        {
            "../assets"
        } else {
            "assets"
        }
        .into(),
        meta_check: AssetMetaCheck::Never,
        ..default()
    };

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(assets).set(WindowPlugin {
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
        WindowedPlugins,
        gui::TerminalEguiPlugin,
        GamePlugin,
        audio::SoundPlugin,
        terminal::TerminalPlugin,
        touch::TouchPlugin,
    ));
    app.run();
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
