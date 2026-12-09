use bevy::prelude::*;
use iyes_progress::Progress;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};

use super::{Art, Glyphs, SCREEN, WHITE, overlay, text_at};
use crate::{
    art::Picture,
    scene::{CREDITS_START, Floor, Scene},
};

pub(super) fn draw(
    buf: &mut Buffer,
    art: &Art,
    scene: Scene,
    floor: Floor,
    elapsed: f32,
    glyphs: &Glyphs,
    touch: bool,
) {
    match scene {
        Scene::AssetLoadFailed => {
            text_at(buf, 68, 18, "Could not load game assets");
            text_at(buf, 67, 20, "Restart the game to retry");
        }
        Scene::Title => {
            text_at(buf, 0, 0, include_str!("title.txt"));
            text_at(buf, 72, 35, "A game by Arthur Grover");
            text_at(buf, 60, 36, "Ported to web and desktop by Isaac Mills");
            if !touch {
                text_at(buf, 72, 38, "'Enter' to Start");
            }
        }
        Scene::Intermission => {
            // The floor title and its prompt share a left margin.
            let (x, prompt) = match floor {
                Floor::First => (68, "'Enter' to Start"),
                Floor::Second => (67, "'Enter' to Start"),
                Floor::Gallery => (64, "'Enter' to Observe"),
                Floor::Boss => (65, "'Enter' to Reclaim the Muffins"),
            };
            text_at(buf, x, 19, floor.title());
            if !touch {
                text_at(buf, x, 21, prompt);
            }
        }
        Scene::Intro => intro(buf, art, elapsed, glyphs.pixel),
        Scene::GameOver | Scene::Reviving => {
            let picture = if scene == Scene::Reviving {
                Picture::GameOver2
            } else {
                Picture::GameOver1
            };
            overlay(buf, art.get(picture), Vec2::splat(0.5), glyphs.pixel);
            if !touch {
                text_at(buf, 65, 38, "'Enter' to Reclaim the Muffins");
            }
        }
        Scene::Finale => finale(buf, art, elapsed, glyphs),
        Scene::LoadingAssets | Scene::LoadingFloor | Scene::Playing => {}
    }
}

pub(super) fn asset_loading(buf: &mut Buffer, progress: Progress) {
    const BAR_WIDTH: u16 = 48;
    // The loader adds one unit for finalizing the state after all assets are ready.
    let total = progress.total.saturating_sub(1);
    let loaded = progress.done.min(total);
    let bar = Rect::new((SCREEN.width - BAR_WIDTH) / 2, 19, BAR_WIDTH, 1);

    text_at(buf, 69, 17, "Loading game assets...");
    buf.set_style(bar, Style::new().bg(Color::Rgb(52, 52, 52)));
    if total > 0 {
        let width = (u64::from(bar.width) * u64::from(loaded) / u64::from(total)) as u16;
        buf.set_style(Rect { width, ..bar }, Style::new().bg(WHITE));
        let label = format!("{loaded} / {total} assets loaded");
        text_at(buf, (SCREEN.width - label.len() as u16) / 2, 21, &label);
    }
}

pub(super) fn floor_loading(buf: &mut Buffer, floor: Floor, error: Option<&str>, touch: bool) {
    if let Some(error) = error {
        text_at(
            buf,
            57,
            18,
            &format!("Could not load {}", floor.level_path()),
        );
        if let Some(reason) = error.lines().next() {
            let reason: String = reason.chars().take(144).collect();
            text_at(buf, 8, 20, &reason);
        }
        if !touch {
            text_at(buf, 70, 22, "'Enter' to Retry");
        }
    } else {
        text_at(buf, 62, 19, &format!("Loading {}...", floor.title()));
    }
}

fn intro(buf: &mut Buffer, art: &Art, elapsed: f32, pixel: char) {
    let (picture, center, x, y, caption) = match elapsed {
        t if t < 16.0 => (
            Picture::Intro1,
            Vec2::new(0.4, -0.25 + 0.1 * t),
            135,
            20,
            if t < 8.0 {
                "The flowers, trees,\nand that sea breeze."
            } else {
                "Another magical,\npeaceful day in Wizcomb."
            },
        ),
        t if t < 29.0 => (
            Picture::Intro2,
            Vec2::new(0.4, 1.5 - 0.2 * (t - 16.0)),
            if t < 24.0 { 135 } else { 130 },
            20,
            if t < 24.0 {
                "A small snack won't\nhurt my wizarding duties."
            } else {
                "I have some splendid muffins!\nThanks to my muffinnomicon."
            },
        ),
        t if t < 36.0 => (
            Picture::Intro3,
            Vec2::splat(0.5),
            62,
            35,
            "NOOOO! WHAT HAPPENED TO MY MUFFINS!!\nIT MUST BE THOSE GOBLINS.",
        ),
        _ => (
            Picture::Intro4,
            Vec2::splat(0.5),
            81,
            13,
            "Unacceptable, I say.",
        ),
    };
    overlay(buf, art.get(picture), center, pixel);
    text_at(buf, x, y, caption);
}

fn finale(buf: &mut Buffer, art: &Art, elapsed: f32, glyphs: &Glyphs) {
    if elapsed < 11.3 {
        let picture = match elapsed {
            t if t < 5.0 => Picture::EndingKnight,
            t if t < 7.0 => Picture::EndingWizard1,
            t if t < 8.8 => Picture::EndingWizard2,
            _ => Picture::EndingWizard3,
        };
        overlay(buf, art.get(picture), Vec2::splat(0.5), glyphs.pixel);
    } else if elapsed < 16.55 {
        // RenderController fills with the brightest distance glyph during the explosion.
        let step = ((elapsed - 14.3).max(0.0) * 4.0) as u8 + 1;
        let shade = 255 / step;
        let glyph = glyphs.shades[glyphs.shades.len() - 1];
        for cell in &mut buf.content {
            cell.set_char(glyph).set_fg(Color::Rgb(shade, shade, shade));
        }
    } else if elapsed < CREDITS_START {
        text_at(buf, 78, SCREEN.height / 2, "Fin.");
    } else {
        text_at(
            buf,
            74,
            SCREEN.height / 2,
            "Game made by:\n\nArthur Grover\n\njellycake222",
        );
    }
}
