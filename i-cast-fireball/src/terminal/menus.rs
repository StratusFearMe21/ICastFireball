use bevy::prelude::*;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Color,
    widgets::{Block, BorderType, Widget},
};

use super::{Art, SCREEN, YELLOW, overlay, text_at};
use crate::{
    art::Picture,
    scene::{CREDITS_START, Floor, Scene},
};

pub(super) fn draw(buf: &mut Buffer, art: &Art, scene: Scene, floor: Floor, elapsed: f32) {
    match scene {
        Scene::Title => {
            text_at(buf, 0, 0, include_str!("title.txt"));
            text_at(buf, 72, 35, "A game by Arthur Grover");
            text_at(buf, 60, 36, "Ported to web and desktop by Isaac Mills");
            text_at(buf, 72, 38, "'Enter' to Start");
            text_at(buf, 72, 39, "'T' for tutorial");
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
            text_at(buf, x, 21, prompt);
        }
        Scene::Intro => intro(buf, art, elapsed),
        Scene::GameOver | Scene::Reviving => {
            let picture = if scene == Scene::Reviving {
                Picture::GameOver2
            } else {
                Picture::GameOver1
            };
            overlay(buf, art.get(picture), Vec2::splat(0.5));
            text_at(buf, 65, 38, "'Enter' to Reclaim the Muffins");
        }
        Scene::Finale => finale(buf, art, elapsed),
        Scene::Playing => {}
    }
}

pub(super) fn tutorial(buf: &mut Buffer) {
    let panel = Rect::new(40, 7, 80, 26);
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(YELLOW)
        .render(panel, buf);

    let left = panel.x + 4;
    let top = panel.y + 2;
    buf.set_string(left, top, "Tutorial", YELLOW);
    text_at(
        buf,
        left,
        top + 2,
        "Clear the goblins from both castle floors and reclaim your muffins.",
    );

    for (row, (key, instruction)) in (top + 5..).zip([
        ("W / A / S / D", "Move forward, left, backward, or right."),
        (
            "Mouse / ← / →",
            "Turn to aim. Click in the game to grab the mouse.",
        ),
        (
            "F / Left mouse button",
            "Hold to cast firebolts while on the ground.",
        ),
        ("Space", "Jump in your movement direction to dodge."),
        (
            "R / Right mouse button",
            "Eat a held muffin to restore full health.",
        ),
        ("E", "Open the archway when close to it in the gallery."),
        ("Enter", "Start, continue, or revive after defeat."),
    ]) {
        buf.set_string(left, row, key, YELLOW);
        text_at(buf, left + 23, row, instruction);
    }

    text_at(
        buf,
        left,
        top + 15,
        "One goblin on each floor drops a muffin. Walk over it to pick it up.\n\
         Muffins disappear quickly. You cast half as fast while holding one.",
    );
    buf.set_string(left, top + 21, "Esc or T to return", YELLOW);
}

fn intro(buf: &mut Buffer, art: &Art, elapsed: f32) {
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
    overlay(buf, art.get(picture), center);
    text_at(buf, x, y, caption);
}

fn finale(buf: &mut Buffer, art: &Art, elapsed: f32) {
    if elapsed < 11.3 {
        let picture = match elapsed {
            t if t < 5.0 => Picture::EndingKnight,
            t if t < 7.0 => Picture::EndingWizard1,
            t if t < 8.8 => Picture::EndingWizard2,
            _ => Picture::EndingWizard3,
        };
        overlay(buf, art.get(picture), Vec2::splat(0.5));
    } else if elapsed < 16.55 {
        // RenderController fills with the brightest distance glyph during the explosion.
        let step = ((elapsed - 14.3).max(0.0) * 4.0) as u8 + 1;
        let shade = 255 / step;
        for cell in &mut buf.content {
            cell.set_char('@').set_fg(Color::Rgb(shade, shade, shade));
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
