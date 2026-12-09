use bevy::{
    asset::{AssetLoader, LoadContext, io::Reader},
    prelude::*,
};
use bevy_asset_loader::prelude::{AssetCollection, AssetCollectionApp};
use bevy_egui::{EguiContext, EguiPreUpdateSet, PrimaryEguiContext, egui};
use bevy_ratatui::windowed::{WindowedSettings, WindowedSystems, fontdb};
use std::sync::Arc;

const FAMILY: &str = "Fireball Mono";
const SYMBOLS: &str = "Fireball Symbols";

#[derive(Asset, TypePath)]
struct TerminalFont(Arc<Vec<u8>>);

#[derive(Default, TypePath)]
struct TerminalFontLoader;

impl AssetLoader for TerminalFontLoader {
    type Asset = TerminalFont;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _context: &mut LoadContext<'_>,
    ) -> std::io::Result<TerminalFont> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(TerminalFont(Arc::new(bytes)))
    }

    fn extensions(&self) -> &[&str] {
        &["ttf", "otf"]
    }
}

#[derive(AssetCollection, Resource)]
pub(crate) struct TerminalFonts {
    #[asset(path = "fonts/FireballMono-Regular.ttf")]
    primary: Handle<TerminalFont>,
    #[asset(path = "fonts/FireballSymbols-Regular.otf")]
    fallback: Handle<TerminalFont>,
}

pub(super) fn install(app: &mut App) {
    app.init_asset::<TerminalFont>()
        .init_asset_loader::<TerminalFontLoader>()
        .init_resource::<WindowedSettings>()
        .init_collection::<TerminalFonts>()
        .add_systems(
            PreUpdate,
            apply_fonts
                .run_if(on_message::<AssetEvent<TerminalFont>>)
                .before(WindowedSystems),
        )
        .add_systems(
            PreUpdate,
            apply_menu_fonts
                .after(EguiPreUpdateSet::InitContexts)
                .before(EguiPreUpdateSet::BeginPass)
                .run_if(
                    on_message::<AssetEvent<TerminalFont>>
                        .or_else(any_match_filter::<Added<PrimaryEguiContext>>),
                ),
        );

    // The windowed renderer needs a font before it can draw the first loading frame.
    let mut settings = app.world_mut().resource_mut::<WindowedSettings>();
    settings
        .fonts
        .load_font_data(include_bytes!("../../assets/fonts/FireballMono-Regular.ttf").to_vec());
    settings.fonts.set_monospace_family(FAMILY);
}

fn apply_fonts(
    handles: Res<TerminalFonts>,
    assets: Res<Assets<TerminalFont>>,
    mut settings: ResMut<WindowedSettings>,
) {
    let Some(primary) = assets.get(&handles.primary) else {
        return;
    };
    let mut fonts = fontdb::Database::new();
    fonts.load_font_source(fontdb::Source::Binary(primary.0.clone()));
    if let Some(fallback) = assets.get(&handles.fallback) {
        fonts.load_font_source(fontdb::Source::Binary(fallback.0.clone()));
    }
    fonts.set_monospace_family(FAMILY);
    settings.fonts = fonts;
}

fn apply_menu_fonts(
    mut context: Single<&mut EguiContext, With<PrimaryEguiContext>>,
    handles: Res<TerminalFonts>,
    assets: Res<Assets<TerminalFont>>,
) {
    let mut fonts = egui::FontDefinitions::empty();
    for (name, handle) in [(FAMILY, &handles.primary), (SYMBOLS, &handles.fallback)] {
        if let Some(font) = assets.get(handle) {
            let data = egui::FontData::from_owned(font.0.as_ref().clone());
            fonts.font_data.insert(name.into(), Arc::new(data));
            for family in fonts.families.values_mut() {
                family.push(name.into());
            }
        }
    }
    context.get_mut().set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn terminal_and_menus_use_the_loaded_fonts() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
                ..default()
            },
        ));
        install(&mut app);
        let menu = app.world_mut().spawn(PrimaryEguiContext).id();
        app.finish();
        app.cleanup();

        let start = Instant::now();
        loop {
            app.update();
            if app.world().resource::<WindowedSettings>().fonts.len() == 2 {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "timed out loading terminal fonts"
            );
            std::thread::sleep(Duration::from_millis(5));
        }

        let settings = app.world().resource::<WindowedSettings>();
        let fonts = &settings.fonts;
        let query = |family| {
            fonts.query(&fontdb::Query {
                families: &[family],
                ..default()
            })
        };
        let primary = query(fontdb::Family::Monospace).unwrap();
        assert_eq!(Some(primary), query(fontdb::Family::Name(FAMILY)));
        assert!(query(fontdb::Family::Name(SYMBOLS)).is_some());

        assert_menu_fonts(app.world_mut(), menu);
        // Android recreates the egui context after resuming with a new GL drawable.
        app.world_mut().despawn(menu);
        let new_menu = app.world_mut().spawn(PrimaryEguiContext).id();
        app.update();
        assert_menu_fonts(app.world_mut(), new_menu);
    }

    fn assert_menu_fonts(world: &mut World, menu: Entity) {
        let mut context = world.get_mut::<EguiContext>(menu).unwrap();
        context
            .get_mut()
            .run_ui(default(), |ui| {
                ui.fonts_mut(|fonts| {
                    for family in [egui::FontFamily::Monospace, egui::FontFamily::Proportional] {
                        assert_eq!(fonts.definitions().families[&family], [FAMILY, SYMBOLS]);
                        let mut font = fonts.fonts.font(&family);
                        let characters = font.characters();
                        for glyph in "Back to Pause Menu 2×…".chars() {
                            assert_eq!(characters[&glyph], [FAMILY]);
                        }
                        for glyph in ['‾', '⅃'] {
                            assert_eq!(characters[&glyph], [SYMBOLS]);
                        }
                        let glyphs: Vec<_> = characters.keys().copied().collect();
                        let cell_width = font.glyph_width('0', 16.0);
                        for glyph in glyphs {
                            assert_eq!(font.glyph_width(glyph, 16.0), cell_width, "{glyph:?}");
                        }
                    }
                });
            })
            .drop_without_applying_deltas();
    }
}
