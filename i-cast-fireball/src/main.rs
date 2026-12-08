#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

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

use avian3d::prelude::*;
use bevy::{
    asset::AssetMetaCheck,
    image::{CompressedImageFormats, ImageLoader},
    prelude::*,
    winit::WinitSettings,
};
use bevy_ratatui::WindowedPlugins;

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    run();
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn start_game() {
    run();
}

fn run() {
    let assets = AssetPlugin {
        // Cargo runs from the nested crate. Packaged binaries use assets/ beside the executable.
        #[cfg(not(target_arch = "wasm32"))]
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

    App::new()
        .add_plugins(DefaultPlugins.set(assets).set(WindowPlugin {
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
        ))
        .run();
}

struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .insert_resource(Time::<Fixed>::from_hz(60.0))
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
