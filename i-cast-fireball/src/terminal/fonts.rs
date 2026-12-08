use bevy::prelude::*;
use bevy_ratatui::windowed::{WindowedFontDatabase, WindowedSettings, fontdb};
use std::sync::Arc;

const FAMILY: &str = "Fireball Mono";
const PRIMARY: &[u8] = include_bytes!("fonts/FireballMono-Regular.ttf");
const FALLBACK: &[u8] = include_bytes!("fonts/FireballSymbols-Regular.otf");

pub(super) fn install(app: &mut App) {
    let mut fonts = fontdb::Database::new();
    fonts.load_font_source(fontdb::Source::Binary(Arc::new(PRIMARY)));
    fonts.load_font_source(fontdb::Source::Binary(Arc::new(FALLBACK)));
    fonts.set_monospace_family(FAMILY);

    app.insert_resource(WindowedFontDatabase(Arc::new(fonts)))
        .init_resource::<WindowedSettings>();
    app.world_mut()
        .resource_mut::<WindowedSettings>()
        .font
        .normal
        .family = FAMILY.into();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_selects_the_bundled_font_and_registers_the_fallback() {
        let mut app = App::new();
        install(&mut app);

        let settings = app.world().resource::<WindowedSettings>();
        let fonts = &app.world().resource::<WindowedFontDatabase>().0;
        let query = |family| {
            fonts.query(&fontdb::Query {
                families: &[fontdb::Family::Name(family)],
                ..default()
            })
        };
        assert_eq!(settings.font.normal.family, "Fireball Mono");
        assert!(query(&settings.font.normal.family).is_some());
        assert!(query("Fireball Symbols").is_some());
    }
}
