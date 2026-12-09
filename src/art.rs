use bevy::{asset::UntypedHandle, ecs::system::SystemParam, prelude::*};
use bevy_asset_loader::prelude::AssetCollection;

// Keep filenames and their indices together so the loading state and renderer share one list.
macro_rules! pictures {
    ($($name:ident => $path:literal),+ $(,)?) => {
        #[derive(Clone, Copy)]
        pub enum Picture { $($name),+ }
        const PATHS: &[&str] = &[$(concat!("images/", $path)),+];
        impl Picture {
            pub const COUNT: usize = PATHS.len();

            pub fn from_path(path: &str) -> Option<Self> {
                match path {
                    $(concat!("images/", $path) => Some(Self::$name),)+
                    _ => None,
                }
            }
        }
    };
}

pictures! {
    Muffin => "Muffin.png",
    EndingKnight => "ending/End Cutscene Knight.png",
    EndingWizard1 => "ending/End Cutscene Wizard1.png",
    EndingWizard2 => "ending/End Cutscene Wizard2.png",
    EndingWizard3 => "ending/End Cutscene Wizard3.png",
    AnimalWell => "gallery/Animal Well.jpg",
    Archway => "gallery/Archway.png",
    Arpeggio => "gallery/Arpeggio.png",
    HorseConnoisseur => "gallery/Horse Connoisseur.jpg",
    MasterSword => "gallery/Master Sword.jpg",
    TacoDog => "gallery/Taco Dog.jpg",
    WindsorCastle => "gallery/Windsor Castle.jpg",
    Beardall => "gallery/beardall.png",
    Jimbo => "gallery/jimbo.jpg",
    GameOver1 => "game over/Game Over 1.png",
    GameOver2 => "game over/Game Over 2.png",
    PaladinAttack1 => "goblin paladin/Attack 1.png",
    PaladinAttack2 => "goblin paladin/Attack 2.png",
    PaladinHurt1 => "goblin paladin/Hurt 1.png",
    PaladinHurt2 => "goblin paladin/Hurt 2.png",
    PaladinWalk1 => "goblin paladin/Walk 1.png",
    PaladinWalk2 => "goblin paladin/Walk 2.png",
    PaladinWalk3 => "goblin paladin/Walk 3.png",
    PaladinWalk4 => "goblin paladin/Walk 4.png",
    RangerAttack1 => "goblin ranger/Attack 1.png",
    RangerAttack2 => "goblin ranger/Attack 2.png",
    RangerAttack3 => "goblin ranger/Attack 3.png",
    HandsEmpty => "hands/Hands Empty.png",
    HandsFireMuffin => "hands/Hands Fire Muffin.png",
    HandsHoldMuffin => "hands/Hands Hold Muffin.png",
    HandsLeftFire => "hands/Hands Left Fire.png",
    HandsRightFire => "hands/Hands Right Fire.png",
    Intro1 => "intro/Intro 1.png",
    Intro2 => "intro/Intro 2.png",
    Intro3 => "intro/Intro 3.png",
    Intro4 => "intro/Intro 4.png",
    KnightHurt => "knight/Knoble Knight Hurt.png",
    KnightIdle => "knight/Knoble Knight Idle.png",
    KnightJump1 => "knight/Knoble Knight Jump 1.png",
    KnightJump2 => "knight/Knoble Knight Jump 2.png",
    KnightWalk1 => "knight/Knoble Knight Walk 1.png",
    KnightWalk2 => "knight/Knoble Knight Walk 2.png",
}

#[derive(Resource)]
pub struct PictureHandles(Vec<Handle<Image>>);

impl AssetCollection for PictureHandles {
    fn create(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        Self(PATHS.iter().map(|&path| server.load(path)).collect())
    }

    fn load(world: &mut World) -> Vec<UntypedHandle> {
        Self::create(world)
            .0
            .into_iter()
            .map(Handle::untyped)
            .collect()
    }
}

#[derive(SystemParam)]
pub struct Art<'w> {
    handles: Option<Res<'w, PictureHandles>>,
    images: Res<'w, Assets<Image>>,
}

impl Art<'_> {
    pub fn get(&self, picture: Picture) -> Option<&Image> {
        self.images.get(&self.handles.as_ref()?.0[picture as usize])
    }
}
