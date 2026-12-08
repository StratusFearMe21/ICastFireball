use avian3d::prelude::*;
use bevy::{
    input::{InputSystems, mouse::AccumulatedMouseMotion},
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

use crate::{
    Layer,
    audio::Cue,
    collision::{Wall, Walls, wall_contact},
    combat::{Attack, spawn_attack},
    scene::{Overlay, Scene},
    touch::{TouchControls, TouchMode},
};

#[derive(Resource)]
pub struct Vitals {
    pub health: f32,
    pub muffin: bool,
}

impl Default for Vitals {
    fn default() -> Self {
        Self {
            health: 5.0,
            muffin: false,
        }
    }
}

#[derive(Component, Default)]
pub struct Wizard {
    yaw: f32,
    jump_velocity: Option<Vec3>,
    next_cast: f32,
    pub hand_until: f32,
    pub left_hand: bool,
    pub safe_until: f32,
}

impl Wizard {
    const RADIUS: f32 = 0.75;
    const EYE_OFFSET: f32 = 0.5;
    const JUMP_SPEED: f32 = 8.0;
    const FALL_ACCELERATION: f32 = 12.0;

    pub fn forward(&self) -> Vec3 {
        Quat::from_rotation_y(-self.yaw) * Vec3::Z
    }

    pub fn airborne(&self) -> bool {
        self.jump_velocity.is_some()
    }

    pub fn eye_position(center: Vec3) -> Vec3 {
        center + Vec3::Y * Self::EYE_OFFSET
    }

    fn step(&mut self, center: Vec3, walk: Vec3, start_jump: bool, dt: f32, walls: &Walls) -> Vec3 {
        let starting_jump = start_jump && !self.airborne();
        let mut movement = walk * (3.0 * dt);
        if let Some(velocity) = self.jump_velocity.as_mut() {
            movement = *velocity * dt;
            movement.y -= 0.5 * Self::FALL_ACCELERATION * dt * dt;
            velocity.y -= Self::FALL_ACCELERATION * dt;
        } else if starting_jump {
            let direction = walk.try_normalize().unwrap_or_else(|| self.forward());
            let mut velocity = direction * Self::JUMP_SPEED;
            // Integrate the original 30 Hz jump arc at the game's 60 Hz update rate.
            velocity.y = Self::JUMP_SPEED * 0.85 - 0.5 * Self::FALL_ACCELERATION / 30.0;
            self.jump_velocity = Some(velocity);
        }

        if let Some((wall, normal)) = wall_contact(walls, center, Self::RADIUS, None)
            && movement.dot(normal) < 0.0
        {
            let tangent = Vec3::new(normal.z, normal.y, -normal.x);
            movement = tangent * movement.dot(tangent);
            if let Some((_, normal)) = wall_contact(walls, center, Self::RADIUS, Some(wall)) {
                let tangent = Vec3::new(normal.z, normal.y, -normal.x);
                movement = tangent * movement.dot(tangent);
            }
            if let Some(velocity) = self.jump_velocity.as_mut() {
                velocity.x = 0.0;
                velocity.z = 0.0;
            }
        }

        let mut center = center + movement;
        if self.jump_velocity.is_some_and(|velocity| velocity.y <= 0.0)
            && center.y <= -Self::EYE_OFFSET + f32::EPSILON
        {
            center.y = -Self::EYE_OFFSET;
            self.jump_velocity = None;
        }
        center
    }
}

#[derive(Resource, Default)]
pub struct Controls {
    walk: Vec2,
    turn: f32,
    mouse_turn: f32,
    jump: bool,
    fire: bool,
    fire_tapped: bool,
    eat: bool,
    pub interact: bool,
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Controls>()
            .init_resource::<TouchControls>()
            .add_systems(
                PreUpdate,
                read_controls
                    .after(InputSystems)
                    .after(crate::touch::read_touch_controls)
                    .run_if(in_state(Scene::Playing).and_then(in_state(Overlay::Closed))),
            )
            .add_systems(OnExit(Overlay::Closed), release_controls)
            .add_systems(OnExit(Scene::Playing), release_controls);
    }
}

pub fn spawn_wizard(commands: &mut Commands) {
    commands.spawn((
        Wizard::default(),
        DespawnOnExit(Scene::Playing),
        RigidBody::Kinematic,
        Position(Vec3::NEG_Y * Wizard::EYE_OFFSET),
        Collider::sphere(Wizard::RADIUS),
        CollisionLayers::new(Layer::Wizard, LayerMask::NONE),
    ));
}

fn read_controls(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut controls: ResMut<Controls>,
    mut window: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    touch_mode: Res<TouchMode>,
    touch: Res<TouchControls>,
) {
    if let Ok((window, mut cursor)) = window.single_mut() {
        if !window.focused {
            if !touch_mode.0 {
                cursor.grab_mode = CursorGrabMode::None;
                cursor.visible = true;
            }
            *controls = Controls::default();
            return;
        }
        if !touch_mode.0 && buttons.just_pressed(MouseButton::Left) {
            cursor.grab_mode = CursorGrabMode::Locked;
            cursor.visible = false;
        }
    }
    let axis =
        |positive, negative| f32::from(keys.pressed(positive)) - f32::from(keys.pressed(negative));
    controls.walk = Vec2::new(
        axis(KeyCode::KeyD, KeyCode::KeyA),
        axis(KeyCode::KeyW, KeyCode::KeyS),
    );
    controls.turn = axis(KeyCode::ArrowRight, KeyCode::ArrowLeft);
    controls.mouse_turn += (motion.delta.x * 0.1).to_radians();
    controls.jump |= keys.just_pressed(KeyCode::Space);
    controls.fire = keys.pressed(KeyCode::KeyF) || buttons.pressed(MouseButton::Left);
    controls.fire_tapped |=
        keys.just_pressed(KeyCode::KeyF) || buttons.just_pressed(MouseButton::Left);
    controls.eat |= keys.just_pressed(KeyCode::KeyR) || buttons.just_pressed(MouseButton::Right);
    controls.interact |= keys.pressed(KeyCode::KeyE);
    controls.walk = (controls.walk + touch.walk).clamp(Vec2::NEG_ONE, Vec2::ONE);
    controls.mouse_turn += touch.turn;
    controls.jump |= touch.jump;
    controls.fire |= touch.fire;
    controls.fire_tapped |= touch.fire_tapped;
    controls.eat |= touch.eat;
    controls.interact |= touch.interact;
}

fn release_controls(
    mut controls: ResMut<Controls>,
    mut windows: Query<&mut CursorOptions, With<PrimaryWindow>>,
    touch_mode: Res<TouchMode>,
) {
    *controls = Controls::default();
    if !touch_mode.0 {
        for mut cursor in &mut windows {
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = true;
        }
    }
}

pub fn control_wizard(
    mut commands: Commands,
    mut input: ResMut<Controls>,
    time: Res<Time<Fixed>>,
    mut vitals: ResMut<Vitals>,
    walls: Walls,
    mut players: Query<(&mut Wizard, &mut Position), Without<Wall>>,
) {
    let Ok((mut wizard, mut pos)) = players.single_mut() else {
        return;
    };
    if vitals.health <= 0.0 {
        return;
    }
    let now = time.elapsed_secs();
    let forward = wizard.forward();
    let movement = forward * input.walk.y + forward.cross(Vec3::Y) * input.walk.x;
    pos.0 = wizard.step(
        pos.0,
        movement,
        std::mem::take(&mut input.jump),
        time.delta_secs(),
        &walls,
    );
    wizard.yaw += std::mem::take(&mut input.mouse_turn) + input.turn * 1.9 * time.delta_secs();
    let tapped = std::mem::take(&mut input.fire_tapped);
    if (tapped || input.fire) && now >= wizard.next_cast && !wizard.airborne() {
        spawn_attack(
            &mut commands,
            Attack::Firebolt,
            Wizard::eye_position(pos.0) - Vec3::Y,
            wizard.forward(),
        );
        commands.trigger(Cue::Bolt);
        if !vitals.muffin {
            wizard.left_hand = !wizard.left_hand;
        }
        wizard.hand_until = now + 0.25;
        wizard.next_cast = now + if vitals.muffin { 1.5 } else { 0.75 };
    }
    if std::mem::take(&mut input.eat) && vitals.muffin {
        vitals.muffin = false;
        vitals.health = 5.0;
        wizard.hand_until = now;
        commands.trigger(Cue::Eat);
    }
}
