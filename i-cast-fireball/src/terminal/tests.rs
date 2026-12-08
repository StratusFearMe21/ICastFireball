use super::*;
use bevy::ecs::system::RunSystemOnce;

mod replay;

#[test]
fn overlay_keeps_clipped_cell_pairs_and_skips_nonopaque_pixels() {
    // The first and last pixels each have one cell clipped by the screen edge.
    let pixels: Vec<_> = (0..81)
        .flat_map(|x| match x {
            0 => [12, 34, 56, 255],
            40 => [23, 45, 67, 255],
            80 => [34, 56, 78, 255],
            _ => [255, 255, 255, 254],
        })
        .collect();
    let mut image = Image::default();
    image.texture_descriptor.size.width = 81;
    image.data = Some(pixels.clone());

    let mut actual = Buffer::empty(SCREEN);
    overlay(&mut actual, Some(&image), Vec2::new(0.5, 0.0));

    let mut scalar = Buffer::empty(SCREEN);
    overlay_row_tail(
        &pixels,
        -1,
        &mut scalar.content[..usize::from(SCREEN.width)],
    );
    assert_eq!(actual, scalar);

    let mut expected = Buffer::empty(SCREEN);
    for (column, color) in [
        (0, Color::Rgb(12, 34, 56)),
        (79, Color::Rgb(23, 45, 67)),
        (80, Color::Rgb(23, 45, 67)),
        (159, Color::Rgb(34, 56, 78)),
    ] {
        expected[(column, 0)].set_char('∎').set_fg(color);
    }
    assert_eq!(actual, expected);
}

#[test]
fn draw_is_main_thread_only_and_its_conditions_are_worker_safe() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .add_plugins(TerminalPlugin);

    app.world_mut()
        .schedule_scope(PostUpdate, |world, schedule| {
            let graph = schedule.graph_mut();
            graph.initialize(world);
            let draw_type = IntoSystem::<(), (), _>::system_type_id(&draw);
            let (_, system, conditions) = graph
                .systems
                .iter()
                .find(|(_, system, _)| system.system_type() == draw_type)
                .expect("terminal draw system");
            assert!(!system.is_send(), "only the window thread may draw");
            assert!(
                conditions.iter().all(|c| c.condition.is_send()),
                "the scheduler may check draw conditions on a worker"
            );
        });
}

// These signatures are taken from Java's UITask framebuffer. FNV-1a covers every
// cell in row order: a big-endian character code followed by its 0x00RRGGBB ink.
pub(super) fn signature(frame: &Buffer) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for cell in &frame.content {
        let ch = cell.symbol().chars().next().unwrap() as u32;
        let Color::Rgb(r, g, b) = cell.fg else {
            panic!("missing RGB ink")
        };
        for byte in ch.to_be_bytes().into_iter().chain([0, r, g, b]) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    hash
}

fn loaded_render_app() -> App {
    use bevy::image::{CompressedImageFormats, ImageLoader};
    use bevy::time::TimeUpdateStrategy;
    use std::time::{Duration, Instant};

    let mut app = crate::tests::game_app();
    app.add_plugins(AssetPlugin {
        file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../assets").into(),
        ..default()
    })
    .init_asset::<Image>()
    .register_asset_loader(ImageLoader::new(CompressedImageFormats::empty()))
    .init_resource::<PictureHandles>()
    .insert_resource(TimeUpdateStrategy::FixedTimesteps(0));
    app.finish();
    app.cleanup();
    let start = Instant::now();
    loop {
        app.update();
        let ready = app
            .world_mut()
            .run_system_once(|art: Art| art.all_loaded())
            .unwrap();
        if ready {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timed out loading artwork"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    app.insert_resource(TimeUpdateStrategy::FixedTimesteps(1));
    app
}

pub(super) fn render_app() -> App {
    let mut app = loaded_render_app();
    app.world_mut()
        .resource_mut::<NextState<Scene>>()
        .set(Scene::Playing);
    app.update();
    app.update();
    app
}

fn check_frame(app: &mut App, scene: Scene, elapsed: f32, expected: u64) {
    let actual = app
        .world_mut()
        .run_system_once(move |art: Art, objects: Objects| {
            let mut renderer = Renderer::default();
            render(
                &mut renderer,
                &art,
                &objects,
                scene,
                Floor::First,
                elapsed,
                Tutorial::Closed,
            );
            signature(&renderer.screen)
        })
        .unwrap();
    assert_eq!(actual, expected, "{scene:?} at {elapsed}s");
}

#[test]
fn tutorial_frame_shows_instructions_and_both_exit_keys() {
    let mut app = render_app();
    app.world_mut()
        .run_system_once(|art: Art, objects: Objects| {
            let mut renderer = Renderer::default();
            render(
                &mut renderer,
                &art,
                &objects,
                Scene::Playing,
                Floor::First,
                0.0,
                Tutorial::Open,
            );
            let text = renderer
                .screen
                .content
                .chunks_exact(usize::from(SCREEN.width))
                .map(|row| row.iter().map(Cell::symbol).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n");
            assert!(text.contains("Tutorial"));
            assert!(text.contains("Hold to cast firebolts"));
            assert!(text.contains("Esc or T to return"));
        })
        .unwrap();
}

#[test]
fn original_terminal_frames() {
    let mut app = render_app();
    for (scene, elapsed, expected) in [
        // The title frame includes both credits and the Enter and T prompts.
        (Scene::Title, 0.0, 0x4ff10fe0866595c4),
        (Scene::Intro, 3.0, 0x48d3ccc6a81dc2d4),
        (Scene::Intermission, 0.0, 0xce4345607b54487d),
        (Scene::Playing, 0.0, 0x616bd4766be757cd),
        (Scene::GameOver, 0.0, 0xff889e54c6daa52d),
        (Scene::Reviving, 1.0, 0xbe65b3823c76f285),
        (Scene::Finale, 8.0, 0x47cee83538634969),
        (Scene::Finale, 15.3, 0xa9bffc2810ded325),
        (Scene::Finale, 23.0, 0xe6082229de96910e),
    ] {
        check_frame(&mut app, scene, elapsed, expected);
    }
    app.world_mut()
        .run_system_once(
            |mut vitals: ResMut<Vitals>, mut wizard: Single<&mut Wizard>| {
                vitals.health = 2.5;
                vitals.muffin = true;
                wizard.hand_until = f32::INFINITY;
            },
        )
        .unwrap();
    check_frame(&mut app, Scene::Playing, 0.0, 0x65db1edd5cb11a57);
}
