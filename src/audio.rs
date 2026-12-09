use bevy::{audio::Volume, prelude::*};
use bevy_asset_loader::prelude::AssetCollection;

use crate::scene::{Floor, Overlay, Scene};

#[derive(AssetCollection, Resource)]
pub(super) struct SoundAssets {
    #[asset(path = "audio/I Cast Fireball Intro.ogg")]
    intro: Handle<AudioSource>,
    #[asset(path = "audio/Game Over.ogg")]
    game_over: Handle<AudioSource>,
    #[asset(path = "audio/The Tower.ogg")]
    tower: Handle<AudioSource>,
    #[asset(path = "audio/A Knoble Knight.ogg")]
    boss: Handle<AudioSource>,
    #[asset(path = "audio/sound effects/Firebolt.ogg")]
    bolt: Handle<AudioSource>,
    #[asset(path = "audio/sound effects/Arrow Shot.ogg")]
    arrow: Handle<AudioSource>,
    #[asset(path = "audio/sound effects/Slashing.ogg")]
    slash: Handle<AudioSource>,
    #[asset(path = "audio/sound effects/Goblin Death.ogg")]
    death: Handle<AudioSource>,
    #[asset(path = "audio/sound effects/Hurt 1.ogg")]
    hurt_1: Handle<AudioSource>,
    #[asset(path = "audio/sound effects/Hurt 2.ogg")]
    hurt_2: Handle<AudioSource>,
    #[asset(path = "audio/sound effects/Eat Muffin.ogg")]
    eat: Handle<AudioSource>,
    #[asset(path = "audio/sound effects/Revive.ogg")]
    revive: Handle<AudioSource>,
    #[asset(path = "audio/knight/Why In My Castle.ogg")]
    castle: Handle<AudioSource>,
    #[asset(path = "audio/sound effects/Knight Hit.ogg")]
    knight_hit: Handle<AudioSource>,
    #[asset(path = "audio/knight/Bro It's Not That Serious.ogg")]
    half_health: Handle<AudioSource>,
    #[asset(path = "audio/end cutscene/You Thought You Could Beat Me.ogg")]
    taunt: Handle<AudioSource>,
    #[asset(path = "audio/end cutscene/I Cast Fireball.ogg")]
    fireball: Handle<AudioSource>,
    #[asset(path = "audio/end cutscene/Explosion.ogg")]
    explosion: Handle<AudioSource>,
}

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

    fn sample(self, sounds: &SoundAssets) -> &Handle<AudioSource> {
        match self {
            Self::Bolt => &sounds.bolt,
            Self::Arrow => &sounds.arrow,
            Self::Slash => &sounds.slash,
            Self::Death => &sounds.death,
            Self::Hurt if fastrand::bool() => &sounds.hurt_1,
            Self::Hurt => &sounds.hurt_2,
            Self::Eat => &sounds.eat,
            Self::Revive => &sounds.revive,
            Self::Castle => &sounds.castle,
            Self::KnightHit => &sounds.knight_hit,
            Self::HalfHealth => &sounds.half_health,
            Self::Taunt => &sounds.taunt,
            Self::Fireball => &sounds.fireball,
            Self::Explosion => &sounds.explosion,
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
            .add_systems(Update, sync_pause.run_if(state_changed::<Overlay>));
    }
}

fn sync_pause(
    overlay: Res<State<Overlay>>,
    mut audio: Query<(&mut PlaybackSettings, Option<&AudioSink>), With<AudioPlayer>>,
) {
    let paused = *overlay.get() != Overlay::Closed;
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
    sounds: Res<SoundAssets>,
    mut commands: Commands,
) {
    commands.spawn((
        AudioPlayer::new(cue.sample(&sounds).clone()),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(cue.volume())),
        DespawnOnExit(*state.get()),
    ));
}

fn soundtrack(
    mut commands: Commands,
    state: Res<State<Scene>>,
    floor: Res<Floor>,
    sounds: Res<SoundAssets>,
) {
    let (track, playback) = match (state.get(), *floor) {
        (Scene::Intro, _) => (&sounds.intro, PlaybackSettings::DESPAWN),
        (Scene::GameOver, _) => (&sounds.game_over, PlaybackSettings::LOOP),
        (Scene::Playing, Floor::Boss) => (&sounds.boss, PlaybackSettings::LOOP),
        (Scene::Playing, Floor::First | Floor::Second) => (&sounds.tower, PlaybackSettings::LOOP),
        _ => return,
    };
    commands.spawn((
        AudioPlayer::new(track.clone()),
        playback,
        DespawnOnExit(*state.get()),
    ));
}
