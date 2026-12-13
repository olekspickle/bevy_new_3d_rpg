use super::spell::FacingTarget;
use super::*;
use bevy_ahoy::CharacterLook;
use bevy_ahoy::input::AccumulatedInput;

/// Falling past this height (e.g. through a hole in the level) teleports the player back
/// to the configured spawn point instead of leaving them to fall forever.
const FALL_RESPAWN_Y: f32 = -100.0;

pub fn plugin(app: &mut App) {
    app.add_systems(
        RunFixedMainLoop,
        aim_from_camera
            .run_if(in_state(Screen::Gameplay))
            .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
    )
    .add_systems(
        FixedUpdate,
        movement
            .run_if(in_state(Screen::Gameplay))
            .in_set(AppSystems::UserInput),
    )
    .add_systems(
        Update,
        (
            tick_jump_timer.in_set(AppSystems::TickTimers),
            respawn_if_fallen.in_set(AppSystems::Update),
        )
            .run_if(in_state(Screen::Gameplay)),
    )
    .add_observer(handle_sprint_in)
    .add_observer(handle_sprint_out)
    .add_observer(toggle_walk)
    .add_observer(face_dash_direction)
    .add_observer(handle_jump)
    .add_observer(handle_land)
    //  .add_observer(handle_attack)
    .add_observer(crouch_in)
    .add_observer(crouch_out);
}

/// [`CharacterLook`] is each player's aim; only the local one follows the camera, remote ones
/// arrive over the network.
fn aim_from_camera(
    camera: Single<&Transform, With<SceneCamera>>,
    mut looks: Query<&mut CharacterLook, With<LocalPlayer>>,
) {
    for mut look in &mut looks {
        *look = CharacterLook::from_quat(camera.rotation);
    }
}

fn movement(
    cfg: Res<Config>,
    actions: Query<(&Action<Movement>, &ActionOf<PlayerInput>)>,
    mut player_q: Query<(&mut Transform, &CharacterLook, Has<FacingTarget>)>,
) {
    for (movement, owner) in &actions {
        let Ok((mut pos, look, aiming)) = player_q.get_mut(**owner) else {
            continue;
        };
        let input_dir = look.movement_direction(**movement);
        if aiming || input_dir.length_squared() <= cfg.player.movement.idle_to_run_threshold {
            continue;
        }
        // rotate model
        let rotation = Quat::from_rotation_y(input_dir.x.atan2(input_dir.z));
        pos.rotation = pos.rotation.slerp(rotation, 0.2);
    }
}

fn handle_sprint_in(
    on: On<Fire<Sprint>>,
    cfg: Res<Config>,
    actions: Query<(&Action<Movement>, &ActionOf<PlayerInput>)>,
    mut ahoy_q: Query<&mut CharacterController>,
) -> Result {
    let entity = on.context;
    // fires every frame while held; reset only happens on movement Complete, so skip idle
    if actions.value_of(entity) == Vec2::ZERO {
        return Ok(());
    }
    if let Ok(mut ahoy) = ahoy_q.get_mut(entity)
        && ahoy.speed == cfg.player.movement.speed()
    {
        ahoy.speed *= cfg.player.movement.sprint_factor;
        debug!("Sprint started for entity: {entity}");
    }

    Ok(())
}

fn handle_sprint_out(
    on: On<Complete<Movement>>,
    cfg: Res<Config>,
    mut ahoy_q: Query<&mut CharacterController>,
) {
    if let Ok(mut ahoy) = ahoy_q.get_mut(on.context)
        && ahoy.speed > cfg.player.movement.speed()
    {
        ahoy.speed = cfg.player.movement.speed();
    }
}

fn toggle_walk(
    on: On<Start<ToggleWalk>>,
    cfg: Res<Config>,
    mut ahoy_q: Query<&mut CharacterController>,
) -> Result {
    let movement = &cfg.player.movement;
    let mut ahoy = ahoy_q.get_mut(on.context)?;
    ahoy.speed = if ahoy.speed < movement.speed() {
        movement.speed()
    } else {
        movement.walk_speed()
    };
    Ok(())
}

fn face_dash_direction(
    on: On<Start<Dash>>,
    actions: Query<(&Action<Movement>, &ActionOf<PlayerInput>)>,
    mut player_q: Query<(&mut Transform, &CharacterLook, &mut AccumulatedInput)>,
) -> Result {
    let (mut pos, look, mut input) = player_q.get_mut(on.context)?;
    let input_dir = look.movement_direction(actions.value_of(on.context));
    if input_dir != Vec3::ZERO {
        // snap so the roll faces where we dash
        pos.rotation = Quat::from_rotation_y(input_dir.x.atan2(input_dir.z));
    } else {
        // without input ahoy dashes along the aim; feed it the model's facing (+Z) instead
        let facing = pos.rotation * Vec3::Z;
        let aim = Quat::from_rotation_y(look.yaw);
        input.last_movement = Some(Vec2::new(
            facing.dot(aim * Vec3::X),
            facing.dot(aim * Vec3::NEG_Z),
        ));
    }
    Ok(())
}

pub fn crouch_in(_: On<Start<Crouch>>, mut player: Query<&mut Collider>) -> Result {
    for mut collider in player.iter_mut() {
        collider.set_scale(Vec3::new(1.0, 0.5, 1.0), 4);
    }

    // TODO: Handle slide

    Ok(())
}

pub fn crouch_out(_: On<Complete<Crouch>>, mut player: Query<&mut Collider>) -> Result {
    for mut collider in player.iter_mut() {
        collider.set_scale(Vec3::ONE, 4);
    }

    // TODO: Handle slide

    Ok(())
}

// fn handle_attack(on: On<Start<Attack>>, mut commands: Commands) {
//     let entity = on.target();
//     // TODO: Hit
// }

/// Start the [`JumpTimer`], it runs until [`PlayerLanded`].
fn handle_jump(on: On<Start<Jump>>, mut player_q: Query<&mut JumpTimer, With<Player>>) -> Result {
    let mut timer = player_q.get_mut(on.context)?;
    timer.reset();
    timer.unpause();

    Ok(())
}

fn handle_land(on: On<PlayerLanded>, mut player_q: Query<&mut JumpTimer, With<Player>>) -> Result {
    let mut timer = player_q.get_mut(on.event_target())?;
    timer.reset();
    timer.pause();

    Ok(())
}

fn tick_jump_timer(time: Res<Time>, mut timers: Query<&mut JumpTimer, With<Player>>) {
    for mut timer in timers.iter_mut() {
        timer.tick(time.delta());
    }
}

fn respawn_if_fallen(
    cfg: Res<Config>,
    mut player_q: Query<
        (
            &mut Transform,
            &mut LinearVelocity,
            &mut CharacterControllerState,
        ),
        With<Player>,
    >,
) {
    for (mut transform, mut velocity, mut state) in &mut player_q {
        if transform.translation.y < FALL_RESPAWN_Y {
            transform.translation = Vec3::from(cfg.player.spawn_pos);
            *velocity = LinearVelocity(Vec3::ZERO);
            *state = CharacterControllerState::default();
        }
    }
}
