use avian3d::prelude::Position;
use bevy::{
    ecs::schedule::{ScheduleLabel, SingleThreadedExecutor},
    input::ButtonState,
};

use super::*;
use crate::{
    audio::Cue,
    combat::spawn_attack,
    enemies::{EnemyKind, spawn_enemy},
    tests::{enter, send_key},
};

#[derive(Resource, Default)]
struct ReplayAudio {
    tick: u32,
    cues: Vec<(u32, &'static str)>,
}

fn replay_app() -> App {
    let mut app = loaded_render_app();
    // fastrand seeds the calling thread. Keep the random draws on the replay thread.
    fastrand::seed(0x1ca5_f1ae);
    app.edit_schedule(OnEnter(Scene::Playing), |schedule| {
        schedule.set_executor(SingleThreadedExecutor::new());
    });
    for schedule in [FixedUpdate.intern(), FixedPostUpdate.intern()] {
        app.edit_schedule(schedule, |schedule| {
            schedule.set_executor(SingleThreadedExecutor::new());
        });
    }
    app.init_resource::<ReplayAudio>().add_observer(
        |cue: On<Cue>, mut audio: ResMut<ReplayAudio>| {
            let name = match *cue {
                Cue::Bolt => "bolt",
                Cue::Death => "goblin death",
                Cue::Taunt => "taunt",
                Cue::Fireball => "fireball",
                Cue::Explosion => "explosion",
                _ => return,
            };
            let tick = audio.tick;
            audio.cues.push((tick, name));
        },
    );
    app
}

fn advance(app: &mut App, tick: u32) {
    app.world_mut().resource_mut::<ReplayAudio>().tick = tick;
    app.update();
}

fn frame(
    mut renderer: Local<Renderer>,
    art: Art,
    objects: Objects,
    scene: Res<State<Scene>>,
    tutorial: Res<State<Tutorial>>,
    floor: Res<Floor>,
    time: Res<SceneClock>,
) -> u64 {
    render(
        &mut renderer,
        &art,
        &objects,
        *scene.get(),
        *floor,
        time.0,
        *tutorial.get(),
    );
    signature(&renderer.screen)
}

#[test]
fn combat_replay_preserves_frames_cast_dodge_and_muffin_timing() {
    use ButtonState::{Pressed, Released};
    use KeyCode::{KeyF, KeyS, Space};

    let mut app = replay_app();
    let draw_frame = app.world_mut().register_system(frame);
    for _ in 0..3 {
        enter(&mut app);
    }
    assert_eq!(
        *app.world().resource::<State<Scene>>().get(),
        Scene::Playing
    );
    let world = app.world_mut();
    spawn_enemy(
        &mut world.commands(),
        EnemyKind::Ranger,
        Vec2::new(0.0, 6.0),
        true,
    );
    spawn_attack(
        &mut world.commands(),
        Attack::Arrow,
        Vec3::new(0.0, -1.0, 5.0),
        Vec3::ZERO,
    );
    world.flush();

    // Tick 16 shows the approaching bolt, arrow and ranger. Ticks 315 and
    // 340 bracket the first muffin blink.
    let checkpoints = [
        (1, 0xf4246fe56c780b64, false, 0),
        (16, 0xeb980b8d6b805b2b, false, 0),
        (30, 0xfbd2509e55c9d963, false, 1),
        (46, 0xacdebe88a4b08567, false, 1),
        (60, 0x7ce1db15b7ac8ca7, true, 1),
        (90, 0xeef806f18f9a469b, true, 1),
        (129, 0xb87dd35a78c92172, false, 1),
        (315, 0x110300fb382ca857, false, 1),
        (340, 0xf79393fe5fc2d165, false, 1),
        (798, 0xf79393fe5fc2d165, false, 1),
        (799, 0xf79393fe5fc2d165, false, 0),
    ];
    let mut previous = 0;
    for (target, hash, airborne, muffin_count) in checkpoints {
        for tick in previous + 1..=target {
            let input: &[_] = match tick {
                1 => &[(KeyF, Pressed)],
                60 => &[(KeyS, Pressed), (Space, Pressed)],
                61 => &[(KeyS, Released), (Space, Released)],
                100 => &[(KeyF, Released)],
                _ => &[],
            };
            for &(key, state) in input {
                send_key(&mut app, key, state);
            }
            advance(&mut app, tick);
        }
        previous = target;
        let world = app.world_mut();
        assert_eq!(
            world.run_system(draw_frame).unwrap(),
            hash,
            "frame at tick {target}"
        );
        let wizard = world.query::<&Wizard>().single(world).unwrap();
        assert_eq!(wizard.airborne(), airborne, "dodge state at tick {target}");
        assert_eq!(
            world.query::<&Muffin>().iter(world).count(),
            muffin_count,
            "muffin drops at tick {target}"
        );
        assert!(
            !world.resource::<Vitals>().muffin,
            "muffin collected at tick {target}"
        );
    }

    let world = app.world_mut();
    let position = world
        .query_filtered::<&Position, With<Wizard>>()
        .single(world)
        .unwrap();
    assert!(
        (-1.26..-1.24).contains(&position.z),
        "the dodge stops at the rear wall"
    );
    assert_eq!(
        world.resource::<ReplayAudio>().cues,
        [(1, "bolt"), (22, "goblin death"), (46, "bolt")]
    );
}

#[test]
fn finale_replay_preserves_timing_and_returns_to_title() {
    let mut app = replay_app();
    let draw_frame = app.world_mut().register_system(frame);
    app.world_mut()
        .resource_mut::<NextState<Scene>>()
        .set(Scene::Finale);
    let mut previous = 0;
    for (target, hash) in [
        (120, 0x32710f6811d4b1d1),
        (419, 0x1cba7c9c056335dd),
        (420, 0x47cee83538634969),
        (678, 0x3b7e4cd9c66bb4b1),
        (679, 0xdca23753cc205325),
        (994, 0xd34c1bac38babe24),
        (1294, 0xe6082229de96910e),
        (1590, 0xe6082229de96910e),
    ] {
        for tick in previous + 1..=target {
            advance(&mut app, tick);
        }
        previous = target;
        assert_eq!(
            app.world_mut().run_system(draw_frame).unwrap(),
            hash,
            "finale frame at tick {target}"
        );
    }
    assert_eq!(
        app.world().resource::<ReplayAudio>().cues,
        [(121, "taunt"), (420, "fireball"), (679, "explosion")]
    );
    for tick in previous + 1..=1600 {
        advance(&mut app, tick);
    }
    assert_eq!(*app.world().resource::<State<Scene>>().get(), Scene::Title);
}
