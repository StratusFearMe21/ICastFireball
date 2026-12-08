use crate::{audio::Cue, enemies::Enemy, level, player::Vitals};
use bevy::{ecs::message::signal_message_update_system, prelude::*};

pub const CREDITS_START: f32 = 21.55;
const CREDITS_DURATION: f32 = 5.0;

#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scene {
    #[default]
    Title,
    Intro,
    Intermission,
    Playing,
    GameOver,
    Reviving,
    Finale,
}

// Keep the current scene and its entities alive while the tutorial is open.
#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tutorial {
    #[default]
    Closed,
    Open,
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
}

#[derive(Resource, Default)]
pub struct SceneClock(pub f32);

#[derive(Resource)]
struct FloorClear(Timer);

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<Scene>()
            .init_state::<Tutorial>()
            .init_resource::<Floor>()
            .init_resource::<Vitals>()
            .init_resource::<SceneClock>()
            .add_systems(OnEnter(Scene::Playing), level::spawn_floor)
            .add_systems(OnExit(Scene::Playing), reset_floor_timer)
            .add_systems(
                OnEnter(Scene::Title),
                |mut floor: ResMut<Floor>, mut vitals: ResMut<Vitals>| {
                    *floor = Floor::First;
                    *vitals = Vitals::default();
                },
            )
            .add_systems(OnEnter(Scene::Reviving), revive)
            .add_systems(
                Update,
                (advance_clock.run_if(in_state(Tutorial::Closed)), menu_input).chain(),
            )
            .configure_sets(
                RunFixedMainLoop,
                RunFixedMainLoopSystems::FixedMainLoop.run_if(in_state(Tutorial::Closed)),
            )
            // Bevy normally retires frame messages after a fixed step.
            .add_systems(
                Last,
                signal_message_update_system.run_if(in_state(Tutorial::Open)),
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
    time: Res<Time>,
    mut clock: ResMut<SceneClock>,
    mut commands: Commands,
) {
    let prior = if state.is_changed() { 0.0 } else { clock.0 };
    clock.0 = prior + time.delta_secs();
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
    tutorial: Res<State<Tutorial>>,
    clock: Res<SceneClock>,
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<Scene>>,
    mut next_tutorial: ResMut<NextState<Tutorial>>,
    #[cfg(not(target_arch = "wasm32"))] mut exit: MessageWriter<AppExit>,
) {
    if *tutorial.get() == Tutorial::Open {
        if keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyT]) {
            next_tutorial.set(Tutorial::Closed);
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        #[cfg(not(target_arch = "wasm32"))]
        exit.write(AppExit::Success);
        #[cfg(target_arch = "wasm32")]
        next.set(Scene::Title);
        return;
    }
    if keys.just_pressed(KeyCode::KeyT) {
        next_tutorial.set(Tutorial::Open);
        return;
    }
    let enter = keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]);
    match state.get() {
        Scene::Title if enter => next.set(Scene::Intro),
        Scene::Intro if enter || clock.0 >= 44.0 => next.set(Scene::Intermission),
        Scene::Intermission if enter => next.set(Scene::Playing),
        Scene::GameOver if enter => next.set(Scene::Reviving),
        Scene::Reviving if clock.0 >= 2.0 => next.set(Scene::Playing),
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
        if clear.0.tick(time.delta()).is_finished() {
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
