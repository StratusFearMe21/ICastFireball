use super::*;
use crate::{
    collision::{Wall, Walls, slide_against_walls, wall_contact},
    combat::{Attack, Muffin, spawn_attack},
    enemies::{Enemy, EnemyKind, spawn_enemy},
    player::{Vitals, Wizard},
    scene::{Floor, Overlay, Scene, SceneClock, SpeedrunTimer},
};
use bevy::{
    asset::AssetPlugin,
    input::{
        ButtonState, InputPlugin,
        keyboard::{Key, KeyboardInput, NativeKey},
    },
    state::app::StatesPlugin,
    time::{Real, TimeUpdateStrategy},
};

fn ticks(app: &mut App, count: usize) {
    for _ in 0..count {
        app.update();
    }
}

pub(super) fn send_key(app: &mut App, key_code: KeyCode, state: ButtonState) {
    let logical_key = match key_code {
        KeyCode::Escape => Key::Escape,
        KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
        _ => Key::Unidentified(NativeKey::Unidentified),
    };
    send_mapped_key(app, key_code, logical_key, state);
}

fn send_mapped_key(app: &mut App, key_code: KeyCode, logical_key: Key, state: ButtonState) {
    app.world_mut().write_message(KeyboardInput {
        key_code,
        logical_key,
        state,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
}

fn key(app: &mut App, key_code: KeyCode, state: ButtonState) {
    send_key(app, key_code, state);
    app.update();
}

pub(super) fn enter(app: &mut App) {
    let from = scene(app);
    key(app, KeyCode::Enter, ButtonState::Pressed);
    key(app, KeyCode::Enter, ButtonState::Released);
    if from == Scene::Intermission && scene(app) == Scene::LoadingFloor {
        wait_for_floor(app);
    }
}

fn update_until(app: &mut App, condition: impl Fn(&App) -> bool) {
    use std::time::{Duration, Instant};

    let started = Instant::now();
    while !condition(app) {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "floor load timed out"
        );
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
}

pub(super) fn wait_for_floor(app: &mut App) {
    update_until(app, |app| {
        let load = app.world().resource::<level::FloorLoad>();
        assert!(
            load.error().is_none(),
            "could not load floor: {:?}",
            load.error()
        );
        scene(app) == Scene::Playing
    });
}

fn scene(app: &App) -> Scene {
    *app.world().resource::<State<Scene>>().get()
}

pub(super) fn game_app() -> App {
    game_app_with_source(App::new())
}

fn game_app_with_source(mut app: App) -> App {
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
            ..default()
        },
        TransformPlugin,
        InputPlugin,
        StatesPlugin,
        GamePlugin,
    ))
    .insert_resource(TimeUpdateStrategy::FixedTimesteps(1));
    app
}

fn enter_floor(floor: Floor) -> App {
    let mut app = game_app();
    app.finish();
    app.cleanup();
    ticks(&mut app, 2);
    *app.world_mut().resource_mut::<Floor>() = floor;
    for expected in [Scene::Intro, Scene::Intermission, Scene::Playing] {
        enter(&mut app);
        assert_eq!(scene(&app), expected);
    }
    ticks(&mut app, 2);
    app
}

fn player_pos(app: &mut App) -> Vec3 {
    let world = app.world_mut();
    world
        .query_filtered::<&Position, With<Wizard>>()
        .single(world)
        .unwrap()
        .0
}

fn attack_at(app: &mut App, attack: Attack, pos: Vec3) {
    let world = app.world_mut();
    spawn_attack(&mut world.commands(), attack, pos, Vec3::Z);
    world.flush();
}

#[test]
fn floors_are_reread_at_runtime_and_can_retry_after_a_load_error() {
    use bevy::asset::io::{
        AssetSourceBuilder, AssetSourceId,
        memory::{Dir, MemoryAssetReader},
    };
    use std::path::Path;

    let files = Dir::default();
    let reader = MemoryAssetReader {
        root: files.clone(),
    };
    let mut app = App::new();
    app.register_asset_source(
        AssetSourceId::Default,
        AssetSourceBuilder::new(move || Box::new(reader.clone())),
    );
    let mut app = game_app_with_source(app);
    app.finish();
    app.cleanup();

    app.world_mut()
        .resource_mut::<NextState<Scene>>()
        .set(Scene::LoadingFloor);
    let load_failed = |app: &App| app.world().resource::<level::FloorLoad>().error().is_some();
    update_until(&mut app, load_failed);
    assert_eq!(scene(&app), Scene::LoadingFloor);

    let path = Path::new(Floor::First.level_path());
    files.insert_asset_text(path, "<broken");
    enter(&mut app);
    update_until(&mut app, load_failed);
    assert_eq!(scene(&app), Scene::LoadingFloor);

    let set_spawn = |x| {
        files.insert_asset_text(
            path,
            &format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg">
                <g id="player"><circle cx="{x}" cy="-3" r="1"/></g>
                <g id="enemies" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape">
                    <circle cx="0" cy="-150" r="1" inkscape:label="Ranger"/>
                </g>
            </svg>"#,
            ),
        );
    };
    set_spawn(2);
    enter(&mut app);
    wait_for_floor(&mut app);
    assert_eq!(player_pos(&mut app).xz(), Vec2::new(2.0, 3.0));

    set_spawn(5);
    app.world_mut()
        .resource_mut::<NextState<Scene>>()
        .set(Scene::Intermission);
    app.update();
    enter(&mut app);
    assert_eq!(player_pos(&mut app).xz(), Vec2::new(5.0, 3.0));
}

#[test]
fn tutorial_opens_from_the_title_and_closes_with_either_key() {
    let mut app = game_app();
    app.finish();
    app.cleanup();
    app.update();

    for close in [KeyCode::Escape, KeyCode::KeyT] {
        key(&mut app, KeyCode::KeyT, ButtonState::Pressed);
        ticks(&mut app, 3);
        assert_eq!(
            *app.world().resource::<State<Overlay>>().get(),
            Overlay::Tutorial { from_pause: false }
        );
        key(&mut app, KeyCode::KeyT, ButtonState::Released);
        enter(&mut app);
        assert_eq!(scene(&app), Scene::Title);

        key(&mut app, close, ButtonState::Pressed);
        key(&mut app, close, ButtonState::Released);
        assert_eq!(
            *app.world().resource::<State<Overlay>>().get(),
            Overlay::Closed
        );
        assert_eq!(scene(&app), Scene::Title);
        assert!(app.should_exit().is_none());
    }
    enter(&mut app);
    assert_eq!(scene(&app), Scene::Intro);
}

#[test]
fn tutorial_pauses_and_restores_the_current_floor() {
    let mut app = enter_floor(Floor::Second);
    app.world_mut().resource_mut::<Vitals>().health = 2.0;
    key(&mut app, KeyCode::Escape, ButtonState::Pressed);
    key(&mut app, KeyCode::Escape, ButtonState::Released);
    assert_eq!(
        *app.world().resource::<State<Overlay>>().get(),
        Overlay::Pause
    );
    app.world_mut()
        .resource_mut::<NextState<Overlay>>()
        .set(Overlay::Tutorial { from_pause: true });
    app.update();
    let pos = player_pos(&mut app);
    let clock = app.world().resource::<SceneClock>().0;
    let fixed = app.world().resource::<Time<Fixed>>().elapsed();

    key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
    ticks(&mut app, 30);
    key(&mut app, KeyCode::KeyW, ButtonState::Released);
    assert_eq!(player_pos(&mut app), pos);
    assert_eq!(app.world().resource::<SceneClock>().0, clock);
    assert_eq!(app.world().resource::<Time<Fixed>>().elapsed(), fixed);

    key(&mut app, KeyCode::Escape, ButtonState::Pressed);
    key(&mut app, KeyCode::Escape, ButtonState::Released);
    assert_eq!(
        *app.world().resource::<State<Overlay>>().get(),
        Overlay::Pause
    );
    assert_eq!(app.world().resource::<Time<Fixed>>().elapsed(), fixed);

    key(&mut app, KeyCode::Escape, ButtonState::Pressed);
    key(&mut app, KeyCode::Escape, ButtonState::Released);
    assert_eq!(
        *app.world().resource::<State<Overlay>>().get(),
        Overlay::Closed
    );
    assert_eq!(scene(&app), Scene::Playing);
    assert!(app.should_exit().is_none());
    assert_eq!(*app.world().resource::<Floor>(), Floor::Second);
    assert_eq!(app.world().resource::<Vitals>().health, 2.0);

    key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
    ticks(&mut app, 8);
    assert!(player_pos(&mut app).z > pos.z);
}

#[test]
fn escape_opens_and_closes_pause_in_every_scene() {
    let mut app = game_app();
    app.finish();
    app.cleanup();

    for current in [
        Scene::Title,
        Scene::Intro,
        Scene::Intermission,
        Scene::Playing,
        Scene::GameOver,
        Scene::Reviving,
        Scene::Finale,
    ] {
        app.world_mut()
            .resource_mut::<NextState<Scene>>()
            .set(if current == Scene::Playing {
                Scene::LoadingFloor
            } else {
                current
            });
        app.update();
        if current == Scene::Playing {
            wait_for_floor(&mut app);
        }
        key(&mut app, KeyCode::Escape, ButtonState::Pressed);
        key(&mut app, KeyCode::Escape, ButtonState::Released);
        assert_eq!(
            *app.world().resource::<State<Overlay>>().get(),
            Overlay::Pause,
            "{current:?}"
        );
        let clock = app.world().resource::<SceneClock>().0;
        let fixed = app.world().resource::<Time<Fixed>>().elapsed();

        enter(&mut app);
        assert_eq!(scene(&app), current);
        assert_eq!(app.world().resource::<SceneClock>().0, clock);
        assert_eq!(app.world().resource::<Time<Fixed>>().elapsed(), fixed);

        app.world_mut()
            .resource_mut::<NextState<Overlay>>()
            .set(Overlay::Enhancements);
        app.update();
        assert_eq!(
            *app.world().resource::<State<Overlay>>().get(),
            Overlay::Enhancements
        );
        key(&mut app, KeyCode::Escape, ButtonState::Pressed);
        key(&mut app, KeyCode::Escape, ButtonState::Released);
        assert_eq!(
            *app.world().resource::<State<Overlay>>().get(),
            Overlay::Pause
        );
        assert_eq!(app.world().resource::<Time<Fixed>>().elapsed(), fixed);

        key(&mut app, KeyCode::Escape, ButtonState::Pressed);
        key(&mut app, KeyCode::Escape, ButtonState::Released);
        assert_eq!(
            *app.world().resource::<State<Overlay>>().get(),
            Overlay::Closed,
            "{current:?}"
        );
        assert_eq!(scene(&app), current);
        assert!(app.world().resource::<Time<Fixed>>().elapsed() > fixed);
        assert!(app.should_exit().is_none());
    }
}

#[test]
fn pause_follows_remapped_escape() {
    let mut app = game_app();
    app.finish();
    app.cleanup();
    app.update();

    for (physical, logical, expected) in [
        (KeyCode::Escape, Key::CapsLock, Overlay::Closed),
        (KeyCode::CapsLock, Key::Escape, Overlay::Pause),
        (KeyCode::Escape, Key::CapsLock, Overlay::Pause),
        (KeyCode::CapsLock, Key::Escape, Overlay::Closed),
    ] {
        send_mapped_key(&mut app, physical, logical.clone(), ButtonState::Pressed);
        app.update();
        send_mapped_key(&mut app, physical, logical, ButtonState::Released);
        app.update();
        assert_eq!(*app.world().resource::<State<Overlay>>().get(), expected);
    }
    assert_eq!(scene(&app), Scene::Title);
    assert!(app.should_exit().is_none());
}

#[test]
fn movement_cast_pickup_and_jump_use_the_fixed_physics_world() {
    let mut app = enter_floor(Floor::First);
    {
        let world = app.world_mut();
        spawn_enemy(
            &mut world.commands(),
            EnemyKind::Ranger,
            Vec2::new(0.0, 3.0),
            true,
        );
        world.flush();
    }
    key(&mut app, KeyCode::KeyF, ButtonState::Pressed);
    key(&mut app, KeyCode::KeyF, ButtonState::Released);
    ticks(&mut app, 18);
    let world = app.world_mut();
    assert_eq!(
        world.query::<&Muffin>().iter(world).count(),
        1,
        "a firebolt must hit the muffin carrier"
    );
    key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
    ticks(&mut app, 28);
    key(&mut app, KeyCode::KeyW, ButtonState::Released);
    assert!((1.3..1.6).contains(&player_pos(&mut app).z));
    assert!(app.world().resource::<Vitals>().muffin);
    app.world_mut().resource_mut::<Vitals>().health = 1.0;
    key(&mut app, KeyCode::KeyR, ButtonState::Pressed);
    assert_eq!(app.world().resource::<Vitals>().health, 5.0);
    assert!(!app.world().resource::<Vitals>().muffin);

    key(&mut app, KeyCode::KeyD, ButtonState::Pressed);
    ticks(&mut app, 100);
    key(&mut app, KeyCode::KeyD, ButtonState::Released);
    assert!(
        (-3.3..-3.1).contains(&player_pos(&mut app).x),
        "wall must stop strafing"
    );
    let start = player_pos(&mut app);
    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    attack_at(&mut app, Attack::Slash, start);
    ticks(&mut app, 33);
    assert!((1.80..1.82).contains(&(player_pos(&mut app).y - start.y)));
    ticks(&mut app, 37);
    let landed = player_pos(&mut app);
    assert!((landed.y - start.y).abs() < 0.02);
    assert_eq!(app.world().resource::<Vitals>().health, 5.0);
    assert!((8.7..9.4).contains(&(landed.z - start.z)));
    let world = app.world_mut();
    assert!(!world.query::<&Wizard>().single(world).unwrap().airborne());
}

#[test]
fn touch_swipes_turn_once_even_with_mouse_motion_and_idle_frames() {
    use bevy::{
        input::{
            mouse::MouseMotion,
            touch::{TouchInput, TouchPhase},
        },
        window::PrimaryWindow,
    };

    let mut app = game_app();
    app.add_plugins(touch::TouchPlugin)
        .insert_resource(touch::TouchMode(true));
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.world_mut()
        .resource_mut::<NextState<Scene>>()
        .set(Scene::LoadingFloor);
    app.finish();
    app.cleanup();
    wait_for_floor(&mut app);

    let send_touch = |app: &mut App, phase, x| {
        app.world_mut().write_message(TouchInput {
            phase,
            position: Vec2::new(x, 180.0),
            window,
            force: None,
            id: 1,
        });
    };
    send_touch(&mut app, TouchPhase::Started, 240.0);
    app.update();
    send_touch(&mut app, TouchPhase::Moved, 250.0);
    send_touch(&mut app, TouchPhase::Moved, 280.0);
    app.world_mut().write_message(MouseMotion {
        delta: Vec2::new(400.0, 0.0),
    });
    app.update();

    let assert_turn = |app: &mut App| {
        let world = app.world_mut();
        let forward = world.query::<&Wizard>().single(world).unwrap().forward();
        let angle = (-forward.x).atan2(forward.z).to_degrees();
        assert!((angle - 18.0).abs() < 0.01, "turned {angle} degrees");
    };
    assert_turn(&mut app);
    ticks(&mut app, 8);
    assert_turn(&mut app);
}

#[test]
fn first_floor_clear_advances_once_when_two_fixed_ticks_run_in_one_frame() {
    let mut app = enter_floor(Floor::First);
    let world = app.world_mut();
    let enemies: Vec<_> = world
        .query_filtered::<Entity, With<Enemy>>()
        .iter(world)
        .collect();
    for enemy in enemies {
        world.despawn(enemy);
    }

    // The first tick starts the timer. After 119 more, it expires on the next tick.
    ticks(&mut app, 120);
    assert_eq!(*app.world().resource::<Floor>(), Floor::First);

    app.insert_resource(TimeUpdateStrategy::FixedTimesteps(2));
    ticks(&mut app, 2);
    assert_eq!(scene(&app), Scene::Intermission);
    assert_eq!(*app.world().resource::<Floor>(), Floor::Second);
}

#[test]
fn both_floors_gallery_and_knights_last_stand() {
    let mut app = enter_floor(Floor::First);
    for (count, next_floor) in [(9, Floor::Second), (11, Floor::Gallery)] {
        let world = app.world_mut();
        assert_eq!(world.query::<&Enemy>().iter(world).count(), count);
        assert_eq!(
            world
                .query::<&Enemy>()
                .iter(world)
                .filter(|e| e.carrier)
                .count(),
            1
        );
        for _ in 0..2 {
            let world = app.world_mut();
            let positions: Vec<_> = world
                .query_filtered::<&Position, With<Enemy>>()
                .iter(world)
                .map(|p| p.0)
                .collect();
            for pos in positions {
                attack_at(&mut app, Attack::Firebolt, pos);
            }
            ticks(&mut app, 46);
        }
        ticks(&mut app, 122);
        assert_eq!(scene(&app), Scene::Intermission);
        assert_eq!(*app.world().resource::<Floor>(), next_floor);
        enter(&mut app);
    }
    key(&mut app, KeyCode::KeyE, ButtonState::Pressed);
    ticks(&mut app, 3);
    assert_eq!(
        scene(&app),
        Scene::Playing,
        "E must require contact with the gallery archway"
    );
    key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
    ticks(&mut app, 190);
    assert_eq!(scene(&app), Scene::Intermission);
    assert_eq!(*app.world().resource::<Floor>(), Floor::Boss);
    key(&mut app, KeyCode::KeyW, ButtonState::Released);
    enter(&mut app);
    for expected_health in [6, 5, 4, 3, 2, 1, 0] {
        let world = app.world_mut();
        let pos = world
            .query_filtered::<&Position, With<Enemy>>()
            .single(world)
            .unwrap()
            .0;
        attack_at(&mut app, Attack::Firebolt, pos);
        ticks(&mut app, 2);
        let world = app.world_mut();
        assert_eq!(
            world.query::<&Enemy>().single(world).unwrap().health,
            expected_health
        );
    }
    assert_eq!(scene(&app), Scene::Playing);
    // The first volley follows the knight's two-second walk and jump.
    ticks(&mut app, 217);
    let world = app.world_mut();
    assert_eq!(
        world
            .query::<&Attack>()
            .iter(world)
            .filter(|&&attack| attack == Attack::Arrow)
            .count(),
        15
    );
    world.resource_mut::<Vitals>().health = 0.4;
    let pos = player_pos(&mut app);
    attack_at(&mut app, Attack::Arrow, pos);
    ticks(&mut app, 3);
    assert_eq!(scene(&app), Scene::Finale);
}

#[test]
fn death_and_revive_restart_the_campaign() {
    let mut app = enter_floor(Floor::First);
    app.world_mut().resource_mut::<Vitals>().health = 0.4;
    attack_at(&mut app, Attack::Arrow, Vec3::NEG_Y * 0.5);
    ticks(&mut app, 3);
    assert_eq!(scene(&app), Scene::GameOver);
    enter(&mut app);
    assert_eq!(scene(&app), Scene::Reviving);
    ticks(&mut app, 123);
    wait_for_floor(&mut app);
    assert_eq!(scene(&app), Scene::Playing);
    assert_eq!(*app.world().resource::<Floor>(), Floor::First);
    assert_eq!(app.world().resource::<Vitals>().health, 5.0);
}

#[test]
fn speedrun_timer_runs_from_the_intro_to_the_start_of_the_finale() {
    use std::time::Duration;

    let mut app = game_app();
    app.finish();
    app.cleanup();
    ticks(&mut app, 2);
    let now = |app: &App| app.world().resource::<Time<Real>>().elapsed();
    let elapsed = |app: &App| app.world().resource::<SpeedrunTimer>().elapsed(now(app));

    assert_eq!(elapsed(&app), None);
    enter(&mut app);
    assert_eq!(scene(&app), Scene::Intro);
    assert_eq!(elapsed(&app), Some(Duration::ZERO));
    let started_at = now(&app);

    key(&mut app, KeyCode::Escape, ButtonState::Pressed);
    key(&mut app, KeyCode::Escape, ButtonState::Released);
    assert_eq!(
        *app.world().resource::<State<Overlay>>().get(),
        Overlay::Pause
    );
    let paused_at = app.world().resource::<SceneClock>().0;
    ticks(&mut app, 30);
    assert_eq!(app.world().resource::<SceneClock>().0, paused_at);
    assert_eq!(elapsed(&app), Some(now(&app) - started_at));
    key(&mut app, KeyCode::Escape, ButtonState::Pressed);
    key(&mut app, KeyCode::Escape, ButtonState::Released);
    enter(&mut app);
    assert_eq!(scene(&app), Scene::Intermission);

    app.world_mut()
        .resource_mut::<NextState<Scene>>()
        .set(Scene::Finale);
    app.update();
    assert_eq!(scene(&app), Scene::Finale);
    let final_time = Some(now(&app) - started_at);
    assert_eq!(elapsed(&app), final_time);
    ticks(&mut app, 60);
    assert_eq!(elapsed(&app), final_time);

    app.world_mut()
        .resource_mut::<NextState<Scene>>()
        .set(Scene::Title);
    app.update();
    assert_eq!(elapsed(&app), final_time);
    enter(&mut app);
    assert_eq!(elapsed(&app), Some(Duration::ZERO));
}

#[test]
fn rangers_need_line_of_sight_and_telegraph_their_shot() {
    let mut app = enter_floor(Floor::First);
    let world = app.world_mut();
    spawn_enemy(
        &mut world.commands(),
        EnemyKind::Ranger,
        Vec2::new(6.0, 2.0),
        false,
    );
    world.flush();
    ticks(&mut app, 65);
    let world = app.world_mut();
    assert_eq!(world.query::<&Attack>().iter(world).count(), 0);
    spawn_enemy(
        &mut world.commands(),
        EnemyKind::Ranger,
        Vec2::new(0.0, 6.0),
        false,
    );
    world.flush();
    ticks(&mut app, 48);
    let world = app.world_mut();
    assert_eq!(world.query::<&Attack>().iter(world).count(), 0);
    ticks(&mut app, 10);
    let world = app.world_mut();
    assert_eq!(world.query::<&Attack>().iter(world).count(), 1);
    ticks(&mut app, 24);
    assert!(app.world().resource::<Vitals>().health < 5.0);
}

#[test]
fn ranger_shoots_toward_the_wizards_height_at_the_start_of_windup() {
    let mut app = enter_floor(Floor::First);
    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    ticks(&mut app, 20);
    let eye = Wizard::eye_position(player_pos(&mut app));
    let ranger = Vec3::new(3.0, 0.0, 5.0);
    let expected = (eye - ranger).normalize();
    assert!(expected.y > 0.25);
    let world = app.world_mut();
    spawn_enemy(&mut world.commands(), EnemyKind::Ranger, ranger.xz(), false);
    world.flush();
    ticks(&mut app, 58);
    let world = app.world_mut();
    let (attack, velocity) = world
        .query::<(&Attack, &LinearVelocity)>()
        .single(world)
        .unwrap();
    assert!(*attack == Attack::Arrow);
    assert!(velocity.normalize().dot(expected) > 0.999);
}

#[test]
fn a_low_firebolt_passes_beneath_the_jumping_knight() {
    let mut app = enter_floor(Floor::Boss);
    // Send two bolts through the same spot on the floor plan during the first jump.
    ticks(&mut app, 165);
    let world = app.world_mut();
    let knight = world
        .query_filtered::<&Position, With<Enemy>>()
        .single(world)
        .unwrap()
        .0;
    assert!(knight.y > 2.5);
    attack_at(
        &mut app,
        Attack::Firebolt,
        Vec3::new(knight.x, -1.0, knight.z),
    );
    ticks(&mut app, 2);
    let world = app.world_mut();
    assert_eq!(world.query::<&Enemy>().single(world).unwrap().health, 7);
    attack_at(&mut app, Attack::Firebolt, knight);
    ticks(&mut app, 2);
    let world = app.world_mut();
    assert_eq!(world.query::<&Enemy>().single(world).unwrap().health, 6);
}

#[test]
fn a_wall_slide_clears_the_wizards_horizontal_jump_velocity() {
    let mut app = enter_floor(Floor::Gallery);
    assert_eq!(
        app.world().resource::<Time<Fixed>>().timestep(),
        Time::<Fixed>::from_hz(60.0).timestep()
    );
    for key in [KeyCode::KeyS, KeyCode::KeyA, KeyCode::Space] {
        send_key(&mut app, key, ButtonState::Pressed);
    }
    ticks(&mut app, 1);
    for key in [KeyCode::KeyS, KeyCode::KeyA, KeyCode::Space] {
        send_key(&mut app, key, ButtonState::Released);
    }
    ticks(&mut app, 33);
    let sliding = player_pos(&mut app);
    assert!(sliding.x > 1.0 && sliding.z < -1.2 && sliding.y > 1.0);
    ticks(&mut app, 40);
    let landed = player_pos(&mut app);
    assert_eq!(landed.xz(), sliding.xz());
    assert_eq!(Wizard::eye_position(landed).y, 0.0);
}

#[test]
fn a_wall_sweep_stops_fast_steps_and_slides_without_blocking_a_passage() {
    use bevy::ecs::system::RunSystemOnce;

    let mut app = enter_floor(Floor::First);
    app.world_mut()
        .run_system_once(|walls: Walls| {
            let start = Vec3::new(0.0, -0.5, 0.0);
            let (rear, blocked) = slide_against_walls(&walls, start, 0.75, Vec3::NEG_Z * 100.0);
            assert!(blocked && (-1.251..-1.247).contains(&rear.z), "{rear:?}");

            let (side, blocked) =
                slide_against_walls(&walls, start, 0.75, Vec3::new(8.0, 0.0, 4.0));
            assert!(blocked && (3.247..3.251).contains(&side.x), "{side:?}");
            assert!((side.z - 4.0).abs() < 0.005, "{side:?}");

            let doorway = Vec3::new(-2.0, -0.5, 34.0);
            let (end, blocked) = slide_against_walls(&walls, doorway, 0.75, Vec3::NEG_X * 7.0);
            assert!(!blocked);
            assert_eq!(end, doorway + Vec3::NEG_X * 7.0);
        })
        .unwrap();
}

#[test]
fn a_beveled_join_fills_the_outer_corner_of_a_wall_run() {
    use bevy::ecs::system::RunSystemOnce;

    let mut app = enter_floor(Floor::First);
    app.world_mut()
        .run_system_once(|walls: Walls| {
            // Beyond both butt-capped segments at the back-right corner, inside the bevel.
            let point = Vec3::new(4.65, 0.0, -2.65);
            assert!(walls.iter().any(|(_, pos, rotation, collider, _)| {
                collider.shape().as_convex_polyhedron().is_some()
                    && collider.contains_point(*pos, *rotation, point)
            }));
            assert!(!walls.iter().any(|(_, pos, rotation, collider, _)| {
                collider.shape().as_cuboid().is_some()
                    && collider.contains_point(*pos, *rotation, point)
            }));
        })
        .unwrap();
}

#[test]
fn a_wall_corner_uses_javas_face_axis_test() {
    use bevy::ecs::system::RunSystemOnce;

    let mut app = enter_floor(Floor::Gallery);
    let world = app.world_mut();
    let wall = world
        .spawn((
            Wall(usize::MAX),
            Position(Vec3::new(0.0, 0.0, 6.0)),
            Rotation::default(),
            Collider::cuboid(1.0, 10.0, 1.0),
        ))
        .id();
    world
        .run_system_once(move |walls: Walls| {
            let center = Vec3::new(1.1, 0.0, 7.1);
            assert_eq!(
                wall_contact(&walls, center, 0.75, None),
                Some((wall, Vec3::X))
            );
        })
        .unwrap();
}

#[test]
fn a_wall_blocks_an_arrow_but_does_not_gate_a_paladins_slash() {
    let mut app = enter_floor(Floor::Gallery);
    let world = app.world_mut();
    world.spawn((
        Wall(usize::MAX),
        Position(Vec3::new(0.0, 0.0, 0.9)),
        Rotation::default(),
        RigidBody::Static,
        Collider::cuboid(2.0, 10.0, 0.2),
    ));
    spawn_attack(
        &mut world.commands(),
        Attack::Arrow,
        Vec3::new(0.0, -0.5, 1.075),
        Vec3::NEG_Z,
    );
    world.flush();
    ticks(&mut app, 2);
    assert_eq!(app.world().resource::<Vitals>().health, 5.0);
    let world = app.world_mut();
    assert_eq!(world.query::<&Attack>().iter(world).count(), 0);
    spawn_enemy(
        &mut world.commands(),
        EnemyKind::Paladin,
        Vec2::new(0.0, 1.6),
        false,
    );
    world.flush();
    ticks(&mut app, 35);
    let world = app.world_mut();
    assert!(*world.query::<&Attack>().single(world).unwrap() == Attack::Slash);
    assert!(world.resource::<Vitals>().health < 5.0);
}
