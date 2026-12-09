use std::time::Duration;

use crate::{audio::Cue, enemies::Enemy, level, player::Vitals, touch::TouchMenu};
use bevy::{
    ecs::message::signal_message_update_system,
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
    time::Real,
};

pub const CREDITS_START: f32 = 21.55;
const CREDITS_DURATION: f32 = 5.0;

#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scene {
    LoadingAssets,
    AssetLoadFailed,
    #[default]
    Title,
    Intro,
    Intermission,
    LoadingFloor,
    Playing,
    GameOver,
    Reviving,
    Finale,
}

// Keep the current scene and its entities alive while a menu is open.
#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Overlay {
    #[default]
    Closed,
    Tutorial {
        from_pause: bool,
    },
    Pause,
    Enhancements,
}

impl Overlay {
    pub fn after_tutorial(from_pause: bool) -> Self {
        if from_pause {
            Self::Pause
        } else {
            Self::Closed
        }
    }
}

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Floor {
    #[default]
    First,
    Second,
    Gallery,
    Boss,
}

impl Floor {
    pub fn title(self) -> &'static str {
        match self {
            Self::First => "First Floor of the Castle",
            Self::Second => "Second Floor of the Castle",
            Self::Gallery => "The Castle's Prestigious Gallery",
            Self::Boss => "The Final Battle",
        }
    }

    pub(crate) fn level_path(self) -> &'static str {
        match self {
            Self::First => "levels/first-floor.svg",
            Self::Second => "levels/second-floor.svg",
            Self::Gallery => "levels/gallery.svg",
            Self::Boss => "levels/boss.svg",
        }
    }
}

#[derive(Resource, Default)]
pub struct SceneClock(pub f32);

#[derive(Resource, Default)]
pub(super) enum SpeedrunTimer {
    #[default]
    Idle,
    Running {
        started_at: Duration,
    },
    Finished {
        elapsed: Duration,
    },
}

impl SpeedrunTimer {
    pub fn elapsed(&self, now: Duration) -> Option<Duration> {
        match *self {
            Self::Idle => None,
            Self::Running { started_at } => Some(now - started_at),
            Self::Finished { elapsed } => Some(elapsed),
        }
    }
}

#[derive(Resource)]
struct FloorClear(Timer);

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<Scene>()
            .init_state::<Overlay>()
            .init_resource::<Floor>()
            .init_resource::<Vitals>()
            .init_resource::<SceneClock>()
            .init_resource::<SpeedrunTimer>()
            .init_resource::<TouchMenu>()
            .init_resource::<level::FloorLoad>()
            .add_systems(OnEnter(Scene::LoadingFloor), level::request_floor)
            .add_systems(OnEnter(Scene::Playing), level::spawn_floor)
            .add_systems(OnEnter(Scene::Title), level::cancel_floor_load)
            .add_systems(
                Update,
                level::finish_floor_load
                    .after(menu_input)
                    .run_if(in_state(Scene::LoadingFloor).and_then(in_state(Overlay::Closed))),
            )
            .add_systems(OnExit(Scene::Playing), reset_floor_timer)
            .add_systems(
                OnEnter(Scene::Title),
                |mut floor: ResMut<Floor>,
                 mut vitals: ResMut<Vitals>,
                 mut speedrun: ResMut<SpeedrunTimer>| {
                    *floor = Floor::First;
                    *vitals = Vitals::default();
                    if matches!(*speedrun, SpeedrunTimer::Running { .. }) {
                        *speedrun = SpeedrunTimer::Idle;
                    }
                },
            )
            .add_systems(
                OnEnter(Scene::Intro),
                |time: Res<Time<Real>>, mut speedrun: ResMut<SpeedrunTimer>| {
                    *speedrun = SpeedrunTimer::Running {
                        started_at: time.elapsed(),
                    };
                },
            )
            .add_systems(
                OnEnter(Scene::Finale),
                |time: Res<Time<Real>>, mut speedrun: ResMut<SpeedrunTimer>| {
                    if let SpeedrunTimer::Running { started_at } = *speedrun {
                        *speedrun = SpeedrunTimer::Finished {
                            elapsed: time.elapsed() - started_at,
                        };
                    }
                },
            )
            .add_systems(OnEnter(Scene::Reviving), revive)
            .add_systems(Update, (advance_clock, menu_input).chain())
            .configure_sets(
                RunFixedMainLoop,
                RunFixedMainLoopSystems::FixedMainLoop.run_if(in_state(Overlay::Closed)),
            )
            // Bevy normally retires frame messages after a fixed step.
            .add_systems(
                Last,
                signal_message_update_system.run_if(not(in_state(Overlay::Closed))),
            )
            .add_systems(
                FixedUpdate,
                floor_clear
                    .after(crate::combat::advance_projectiles)
                    .run_if(in_state(Scene::Playing)),
            );
    }
}

fn advance_clock(
    state: Res<State<Scene>>,
    overlay: Res<State<Overlay>>,
    time: Res<Time>,
    mut clock: ResMut<SceneClock>,
    mut commands: Commands,
) {
    if state.is_changed() {
        clock.0 = 0.0;
    }
    if *overlay.get() != Overlay::Closed {
        return;
    }
    let prior = clock.0;
    clock.0 += time.delta_secs();
    if *state.get() == Scene::Finale {
        for (at, cue) in [
            (2.0, Cue::Taunt),
            (7.0, Cue::Fireball),
            (11.3, Cue::Explosion),
        ] {
            if prior < at && clock.0 >= at {
                commands.trigger(cue);
            }
        }
    }
}

fn menu_input(
    state: Res<State<Scene>>,
    overlay: Res<State<Overlay>>,
    clock: Res<SceneClock>,
    keys: Res<ButtonInput<KeyCode>>,
    mut keyboard: MessageReader<KeyboardInput>,
    mut next: ResMut<NextState<Scene>>,
    mut next_overlay: ResMut<NextState<Overlay>>,
    mut touch: ResMut<TouchMenu>,
    floor: Res<Floor>,
    assets: Res<AssetServer>,
    mut load: ResMut<level::FloorLoad>,
    #[cfg(target_arch = "wasm32")] mut pointer_locked: Local<bool>,
) {
    let escape = keyboard.read().fold(false, |pressed, event| {
        pressed
            || (event.logical_key == Key::Escape
                && event.state == ButtonState::Pressed
                && !event.repeat)
    });
    let touch = std::mem::take(&mut *touch);
    if matches!(state.get(), Scene::LoadingAssets | Scene::AssetLoadFailed) {
        return;
    }
    let escape = escape || touch.pause;
    let tutorial = keys.just_pressed(KeyCode::KeyT);
    let pause = escape;
    #[cfg(target_arch = "wasm32")]
    let pause = {
        // The browser can consume Escape when releasing pointer lock.
        let locked = web_sys::window()
            .and_then(|window| window.document())
            .is_some_and(|document| document.pointer_lock_element().is_some());
        let unlocked = std::mem::replace(&mut *pointer_locked, locked) && !locked;
        pause || (*state.get() == Scene::Playing && unlocked)
    };
    match overlay.get() {
        Overlay::Tutorial { from_pause } => {
            if escape || tutorial {
                next_overlay.set(Overlay::after_tutorial(*from_pause));
            }
            return;
        }
        Overlay::Pause => {
            if escape {
                next_overlay.set(Overlay::Closed);
            }
            return;
        }
        Overlay::Enhancements => {
            if escape {
                next_overlay.set(Overlay::Pause);
            }
            return;
        }
        Overlay::Closed if pause => {
            next_overlay.set(Overlay::Pause);
            return;
        }
        Overlay::Closed if tutorial => {
            next_overlay.set(Overlay::Tutorial { from_pause: false });
            return;
        }
        Overlay::Closed => {}
    }
    let enter = touch.advance || keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]);
    match state.get() {
        Scene::Title if enter => next.set(Scene::Intro),
        Scene::Intro if enter || clock.0 >= 44.0 => next.set(Scene::Intermission),
        Scene::Intermission if enter => next.set(Scene::LoadingFloor),
        Scene::LoadingFloor if enter && load.error().is_some() => load.start(*floor, &assets),
        Scene::GameOver if enter => next.set(Scene::Reviving),
        Scene::Reviving if clock.0 >= 2.0 => next.set(Scene::LoadingFloor),
        Scene::Finale
            if clock.0 >= CREDITS_START
                && (enter || clock.0 >= CREDITS_START + CREDITS_DURATION) =>
        {
            next.set(Scene::Title);
        }
        _ => {}
    }
}

fn revive(mut commands: Commands, mut floor: ResMut<Floor>, mut vitals: ResMut<Vitals>) {
    *floor = Floor::First;
    *vitals = Vitals::default();
    commands.trigger(Cue::Revive);
}

fn floor_clear(
    mut commands: Commands,
    enemies: Query<&Enemy>,
    mut floor: ResMut<Floor>,
    clear: Option<ResMut<FloorClear>>,
    time: Res<Time<Fixed>>,
    mut next: ResMut<NextState<Scene>>,
    vitals: Res<Vitals>,
) {
    if !matches!(*floor, Floor::First | Floor::Second)
        || !enemies.is_empty()
        || vitals.health <= 0.0
    {
        return;
    }
    if let Some(mut clear) = clear {
        // More fixed ticks can run before Bevy applies the scene transition.
        if clear.0.tick(time.delta()).just_finished() {
            *floor = if *floor == Floor::First {
                Floor::Second
            } else {
                Floor::Gallery
            };
            next.set(Scene::Intermission);
        }
    } else {
        commands.insert_resource(FloorClear(Timer::from_seconds(2.0, TimerMode::Once)));
    }
}

fn reset_floor_timer(mut commands: Commands) {
    commands.remove_resource::<FloorClear>();
}
