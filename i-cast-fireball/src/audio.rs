use bevy::{audio::Volume, prelude::*};
use std::collections::HashMap;

use crate::scene::{Floor, Scene, Tutorial};

#[derive(Event, Copy, Clone)]
pub enum Cue {
    Bolt,
    Arrow,
    Slash,
    Death,
    Hurt,
    Eat,
    Revive,
    Castle,
    KnightHit,
    HalfHealth,
    Taunt,
    Fireball,
    Explosion,
}

impl Cue {
    fn volume(self) -> f32 {
        match self {
            Self::Bolt | Self::KnightHit => 0.9,
            Self::Arrow | Self::Slash | Self::Hurt => 0.8,
            Self::Death => 0.75,
            _ => 1.0,
        }
    }

    fn path(self) -> &'static str {
        match self {
            Self::Bolt => "audio/sound effects/Firebolt.ogg",
            Self::Arrow => "audio/sound effects/Arrow Shot.ogg",
            Self::Slash => "audio/sound effects/Slashing.ogg",
            Self::Death => "audio/sound effects/Goblin Death.ogg",
            Self::Hurt if fastrand::bool() => "audio/sound effects/Hurt 1.ogg",
            Self::Hurt => "audio/sound effects/Hurt 2.ogg",
            Self::Eat => "audio/sound effects/Eat Muffin.ogg",
            Self::Revive => "audio/sound effects/Revive.ogg",
            Self::Castle => "audio/knight/Why In My Castle.ogg",
            Self::KnightHit => "audio/sound effects/Knight Hit.ogg",
            Self::HalfHealth => "audio/knight/Bro It's Not That Serious.ogg",
            Self::Taunt => "audio/end cutscene/You Thought You Could Beat Me.ogg",
            Self::Fireball => "audio/end cutscene/I Cast Fireball.ogg",
            Self::Explosion => "audio/end cutscene/Explosion.ogg",
        }
    }
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(play_cue)
            .add_systems(OnEnter(Scene::Playing), soundtrack)
            .add_systems(OnEnter(Scene::Intro), soundtrack)
            .add_systems(OnEnter(Scene::GameOver), soundtrack)
            .add_systems(Update, pause_for_tutorial.run_if(state_changed::<Tutorial>));
    }
}

fn pause_for_tutorial(
    tutorial: Res<State<Tutorial>>,
    mut audio: Query<(&mut PlaybackSettings, Option<&AudioSink>), With<AudioPlayer>>,
) {
    let paused = *tutorial.get() == Tutorial::Open;
    for (mut settings, sink) in &mut audio {
        settings.paused = paused;
        if let Some(sink) = sink {
            if paused {
                sink.pause();
            } else {
                sink.play();
            }
        }
    }
}

fn play_cue(
    cue: On<Cue>,
    state: Res<State<Scene>>,
    assets: Res<AssetServer>,
    mut samples: Local<HashMap<&'static str, Handle<AudioSource>>>,
    mut commands: Commands,
) {
    let path = cue.path();
    let sample = samples.entry(path).or_insert_with(|| assets.load(path));
    commands.spawn((
        AudioPlayer::new(sample.clone()),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(cue.volume())),
        DespawnOnExit(*state.get()),
    ));
}

fn soundtrack(
    mut commands: Commands,
    state: Res<State<Scene>>,
    floor: Res<Floor>,
    assets: Res<AssetServer>,
) {
    let (track, playback) = match (state.get(), *floor) {
        (Scene::Intro, _) => ("audio/I Cast Fireball Intro.ogg", PlaybackSettings::DESPAWN),
        (Scene::GameOver, _) => ("audio/Game Over.ogg", PlaybackSettings::LOOP),
        (Scene::Playing, Floor::Boss) => ("audio/A Knoble Knight.ogg", PlaybackSettings::LOOP),
        (Scene::Playing, Floor::First | Floor::Second) => {
            ("audio/The Tower.ogg", PlaybackSettings::LOOP)
        }
        _ => return,
    };
    commands.spawn((
        AudioPlayer::new(assets.load(track)),
        playback,
        DespawnOnExit(*state.get()),
    ));
}
