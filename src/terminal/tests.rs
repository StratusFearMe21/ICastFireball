use super::*;
use bevy::ecs::system::RunSystemOnce;
use iyes_progress::Progress;

mod replay;

#[test]
fn startup_bar_counts_only_assets() {
    for (done, total, expected_fill, expected_label) in [
        (0, 1, 0, ""),
        (24, 49, 24, "24 / 48 assets loaded"),
        (49, 49, 48, "48 / 48 assets loaded"),
    ] {
        let mut screen = Buffer::empty(SCREEN);
        menus::asset_loading(&mut screen, Progress { done, total });

        let mut rows = screen.content.chunks_exact(usize::from(SCREEN.width));
        let bar = rows.nth(19).unwrap();
        let filled = bar.iter().filter(|cell| cell.bg == WHITE).count();
        assert_eq!(filled, expected_fill);
        assert_eq!(
            bar.iter().filter(|cell| cell.bg != Color::Reset).count(),
            48
        );

        let label: String = rows.nth(1).unwrap().iter().map(Cell::symbol).collect();
        assert_eq!(label.trim(), expected_label);
    }
}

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

    for multiplier in [1, 4] {
        let area = Rect::new(0, 0, SCREEN.width * multiplier, SCREEN.height * multiplier);
        let stride = usize::from(area.width);
        for glyph in ['∎', '█'] {
            let mut actual = Buffer::empty(area);
            overlay(&mut actual, Some(&image), Vec2::new(0.5, 0.0), glyph);

            let mut scalar = Buffer::empty(area);
            for row in scalar
                .content
                .chunks_exact_mut(stride)
                .take(multiplier.into())
            {
                overlay_row_tail(
                    &pixels,
                    -i32::from(multiplier),
                    2 * i32::from(multiplier),
                    row,
                    glyph,
                );
            }
            assert_eq!(actual, scalar);

            let mut expected = Buffer::empty(area);
            for (column, color) in [
                (0, Color::Rgb(12, 34, 56)),
                (79, Color::Rgb(23, 45, 67)),
                (80, Color::Rgb(23, 45, 67)),
                (159, Color::Rgb(34, 56, 78)),
            ] {
                for y in 0..multiplier {
                    for x in column * multiplier..(column + 1) * multiplier {
                        expected[(x, y)].set_char(glyph).set_fg(color);
                    }
                }
            }
            assert_eq!(actual, expected);
        }
    }
}

#[test]
fn high_resolution_frame_is_downsampled_and_centered_in_a_small_terminal() {
    let mut source = Buffer::empty(Rect::new(0, 0, 320, 80));
    source[(1, 1)].set_char('A');
    source[(319, 79)].set_char('B');
    let mut target = Buffer::empty(Rect::new(0, 0, 160, 60));

    present(&source, &mut target);

    assert_eq!(target[(0, 10)].symbol(), "A");
    assert_eq!(target[(159, 49)].symbol(), "B");
    assert_eq!(target[(0, 9)].symbol(), " ");
    assert_eq!(target[(159, 50)].symbol(), " ");
}

#[test]
fn windowed_context_receives_game_frames_without_a_drawable() {
    let mut app = crate::tests::game_app();
    app.init_asset::<Image>()
        .insert_resource(WindowedContext::init().unwrap())
        .add_plugins(TerminalPlugin);
    app.finish();
    app.cleanup();
    app.update();
    let mut terminal = app.world_mut().resource_mut::<WindowedContext>();
    assert_eq!(terminal.get_frame().count(), 1);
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

fn render_app_loading_assets(mut app: App) -> App {
    use bevy::{
        audio::AudioLoader,
        image::{CompressedImageFormats, ImageLoader},
        time::TimeUpdateStrategy,
    };

    app.init_asset::<Image>()
        .register_asset_loader(ImageLoader::new(CompressedImageFormats::empty()))
        .init_asset::<AudioSource>()
        .init_asset_loader::<AudioLoader>()
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(0));
    fonts::install(&mut app);
    crate::gui::register_assets(&mut app);
    crate::load_game_assets(&mut app);
    app.finish();
    app.cleanup();
    app
}

fn wait_for_title(app: &mut App) {
    use bevy::time::TimeUpdateStrategy;
    use std::time::{Duration, Instant};

    let start = Instant::now();
    while *app.world().resource::<State<Scene>>().get() != Scene::Title {
        assert_eq!(
            *app.world().resource::<State<Scene>>().get(),
            Scene::LoadingAssets,
            "game assets failed to load"
        );
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timed out loading game assets"
        );
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    app.insert_resource(TimeUpdateStrategy::FixedTimesteps(1));
}

fn loaded_render_app() -> App {
    let mut app = render_app_loading_assets(crate::tests::game_app());
    wait_for_title(&mut app);
    app
}

#[test]
fn intro_starts_with_its_soundtrack_and_artwork_loaded() {
    let mut app = crate::tests::game_app();
    app.add_plugins(crate::audio::SoundPlugin);
    let mut app = render_app_loading_assets(app);
    crate::tests::enter(&mut app);
    assert_eq!(
        *app.world().resource::<State<Scene>>().get(),
        Scene::LoadingAssets
    );
    wait_for_title(&mut app);
    crate::tests::enter(&mut app);
    let world = app.world_mut();
    assert_eq!(*world.resource::<State<Scene>>().get(), Scene::Intro);
    let track = world.query::<&AudioPlayer>().single(world).unwrap();
    assert!(
        world
            .resource::<Assets<AudioSource>>()
            .get(&track.0)
            .is_some()
    );
    assert!(
        world
            .run_system_once(|art: Art| art.get(crate::art::Picture::Intro1).is_some())
            .unwrap()
    );
}

pub(super) fn render_app() -> App {
    let mut app = loaded_render_app();
    app.world_mut()
        .resource_mut::<NextState<Scene>>()
        .set(Scene::LoadingFloor);
    app.update();
    crate::tests::wait_for_floor(&mut app);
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
                &RenderSettings::default(),
                false,
            );
            signature(&renderer.screen)
        })
        .unwrap();
    assert_eq!(actual, expected, "{scene:?} at {elapsed}s");
}

#[test]
fn terminal_frames() {
    let mut app = render_app();
    for (scene, elapsed, expected) in [
        // The title frame includes both credits and the Enter prompt.
        (Scene::Title, 0.0, 0x73bed4334880cc6d),
        (Scene::Intro, 3.0, 0x48d3ccc6a81dc2d4),
        (Scene::Intermission, 0.0, 0xce4345607b54487d),
        // Gameplay uses the current joined wall geometry.
        (Scene::Playing, 0.0, 0x70c10b007512eaed),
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
    check_frame(&mut app, Scene::Playing, 0.0, 0xd0ef865741834caf);
}

#[test]
fn resolution_changes_the_gameplay_grid_and_scales_the_health_bar() {
    let mut app = render_app();
    app.world_mut()
        .run_system_once(|art: Art, objects: Objects| {
            let mut renderer = Renderer::default();
            for (resolution, width, height) in [
                (Resolution::X1, 160, 40),
                (Resolution::X2, 320, 80),
                (Resolution::X4, 640, 160),
                (Resolution::X1, 160, 40),
            ] {
                let settings = RenderSettings {
                    resolution,
                    ..default()
                };
                render(
                    &mut renderer,
                    &art,
                    &objects,
                    Scene::Playing,
                    Floor::First,
                    0.0,
                    &settings,
                    false,
                );
                let frame = &renderer.screen;
                assert_eq!(frame.area, Rect::new(0, 0, width, height));
                assert_eq!(settings.screen(Scene::Intro), SCREEN);

                let center = width / 2;
                let bar_top = height - 2 * resolution as u16;
                let red = Color::Rgb(197, 15, 31);
                assert_ne!(frame[(center, bar_top - 1)].fg, red);
                assert_eq!(frame[(center, bar_top)].fg, red);
                assert_eq!(frame[(center, height - 1)].fg, red);
                assert!(
                    frame
                        .content
                        .iter()
                        .any(|cell| cell.fg == WALL_COLOR && cell.symbol() != " ")
                );
            }
        })
        .unwrap();
}

#[test]
fn better_characters_change_glyphs_without_changing_cell_colors() {
    let mut app = render_app();
    app.world_mut()
        .run_system_once(|art: Art, objects: Objects| {
            let mut renderer = Renderer::default();
            for (scene, elapsed, changes) in [
                (
                    Scene::Playing,
                    0.0,
                    &[("∎", "█"), ("#", "▓"), ("/", "╱")][..],
                ),
                (Scene::GameOver, 0.0, &[("∎", "█")]),
                (Scene::Finale, 15.3, &[("@", "█")]),
            ] {
                let mut frame = |settings| {
                    render(
                        &mut renderer,
                        &art,
                        &objects,
                        scene,
                        Floor::First,
                        elapsed,
                        &settings,
                        false,
                    );
                    renderer.screen.clone()
                };
                let original = frame(RenderSettings::default());
                let enhanced = frame(RenderSettings {
                    better_characters: true,
                    ..default()
                });
                let cells = original.content.iter().zip(&enhanced.content);
                assert!(
                    cells
                        .clone()
                        .all(|(old, new)| old.fg == new.fg && old.bg == new.bg)
                );
                for &(before, after) in changes {
                    assert!(
                        cells
                            .clone()
                            .any(|(old, new)| old.symbol() == before && new.symbol() == after)
                    );
                }
                if scene == Scene::Playing {
                    assert!(cells.clone().any(|(old, new)| old.fg == WALL_COLOR
                        && old.symbol().is_ascii()
                        && matches!(new.symbol(), "░" | "▒" | "▓")));
                }
                assert_eq!(frame(RenderSettings::default()), original);
            }
        })
        .unwrap();
}
