use super::*;
use crate::shared::InputSettings;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
use bevy_enhanced_input::prelude::Press;

pub fn plugin(app: &mut App) {
    app.add_input_context::<PlayerInput>()
        .add_input_context::<LocalInput>()
        .add_observer(on_modal_add)
        .add_observer(reload_player_bindings);
}

#[derive(InputAction)]
#[action_output(bool)]
pub struct ZoomView;

#[derive(InputAction)]
#[action_output(bool)]
pub struct Sprint;

#[derive(InputAction)]
#[action_output(bool)]
pub struct CastSpell;

#[derive(InputAction)]
#[action_output(bool)]
pub struct ToggleRagdoll;

#[derive(InputAction)]
#[action_output(bool)]
pub struct ToggleWalk;

#[derive(Component, Default)]
#[component(on_add = PlayerInput::on_add)]
pub(crate) struct PlayerInput;

impl PlayerInput {
    /// Reads the current keyboard/mouse bindings from [`Settings::input_map`] so rebinding in the
    /// keybind editor takes effect.
    ///
    /// Note: Gamepad isn't rebindable (see [`InputSettings`]), so those
    /// stick around as fixed fallback bindings alongside whatever the player
    /// configured for keyboard/mouse.
    fn on_add(mut world: DeferredWorld, ctx: HookContext) {
        let InputSettings {
            forward,
            left,
            backward,
            right,
            jump,
            dash,
            sprint,
            crouch,
            ..
        } = world.resource::<Settings>().input_map.clone();

        world
            .commands()
            .entity(ctx.entity)
            .apply_scene(bsn! {
                Actions<PlayerInput> [
                    Action<Movement>::new()
                    DeadZone
                    ~Scale::splat(0.3)
                    Bindings [
                        {preset::cardinal::new(forward[0], right[0], backward[0], left[0])}
                        --
                        {preset::cardinal::new(forward[1], right[1], backward[1], left[1])}
                        --
                        {preset::cardinal::new(forward[2], right[2], backward[2], left[2])}
                        --
                        {preset::axial::left_stick()}
                    ]
                    --
                    Action<Crouch>::new()
                    ActionSettings { require_reset: true }
                    Bindings [
                        Binding({crouch[0]}) -- Binding({crouch[1]}) -- Binding({crouch[2]})
                        --
                        Binding(GamepadButton::East)
                    ]
                    --
                    Action<Jump>::new()
                    // ahoy reads every Fire; holding would burn all air jumps in one press
                    Press
                    Bindings [
                        Binding({jump[0]}) -- Binding({jump[1]}) -- Binding({jump[2]})
                        --
                        Binding(GamepadButton::South)
                    ]
                    --
                    Action<Sprint>::new()
                    Bindings [
                        Binding({sprint[0]}) -- Binding({sprint[1]}) -- Binding({sprint[2]})
                        --
                        Binding(GamepadButton::LeftThumb)
                    ]
                    --
                    Action<Dash>::new()
                    Press
                    Bindings [
                        Binding({dash[0]}) -- Binding({dash[1]}) -- Binding({dash[2]})
                        --
                        Binding(GamepadButton::LeftTrigger)
                    ]
                    --
                    Action<ToggleRagdoll>::new()
                    Press
                    Bindings [Binding(KeyCode::KeyR) -- Binding(GamepadButton::North)]
                    --
                    Action<ToggleWalk>::new()
                    Press
                    Bindings [Binding(KeyCode::CapsLock) -- Binding(GamepadButton::DPadDown)]
                    --
                    Action<CastSpell>::new()
                    Bindings [Binding(MouseButton::Left) -- Binding(GamepadButton::RightTrigger2)]
                ]
            })
            .insert((
                ModalInput,
                ContextActivity::<ModalInput>::INACTIVE,
                ContextActivity::<PlayerInput>::ACTIVE,
            ));
    }
}

/// Per-frame, client-only actions (camera look, menu). Kept out of [`PlayerInput`] so a
/// per-tick (networked) evaluation of gameplay input can't drop mouse motion between ticks.
#[derive(Component, Default)]
#[component(on_add = LocalInput::on_add)]
pub(crate) struct LocalInput;

impl LocalInput {
    fn on_add(mut world: DeferredWorld, ctx: HookContext) {
        world.commands().entity(ctx.entity).apply_scene(bsn! {
            Actions<LocalInput> [
                Action<RotateCamera>::new()
                Bindings [
                    // tweak mouse and right stick sensitivity in Scale::splat values
                    Binding::mouse_motion()
                    ~Scale::splat(0.07)
                    --
                    {preset::axial::new(
                        (GamepadAxis::RightStickX, Scale::splat(4.0), DeadZone::default()),
                        (GamepadAxis::RightStickY, Scale::splat(4.0), DeadZone::default())
                    )}
                ]
                --
                Action<Escape>::new()
                ActionSettings { require_reset: true }
                Bindings [Binding(KeyCode::Escape) -- Binding(GamepadButton::Select)]
            ]
        });
    }
}

fn on_modal_add(
    _: On<Add<ModalRoot>>,
    mut commands: Commands,
    players_q: Query<Entity, With<LocalPlayer>>,
) {
    // TODO: only do that for the player that called the modal
    for e in players_q.iter() {
        commands.entity(e).insert_if_new(modal_ctx_active());
    }
}

/// Rebuild the live player's bindings from [`Settings::input_map`] whenever the keybind editor
/// commits a change, so a rebind takes effect immediately instead of only on the next respawn.
fn reload_player_bindings(
    _: On<SettingsChanged>,
    mut commands: Commands,
    players_q: Query<Entity, With<PlayerInput>>,
) {
    for player in &players_q {
        // `on_add` only fires on a fresh insertion, so the actions have to actually be removed
        // first - re-inserting an already-present `PlayerInput` marker would be a no-op.
        commands
            .entity(player)
            .despawn_related::<Actions<PlayerInput>>()
            .remove::<PlayerInput>()
            .insert(PlayerInput);
    }
}

pub fn modal_ctx_active() -> impl Bundle {
    (
        ContextActivity::<ModalInput>::ACTIVE,
        ContextActivity::<PlayerInput>::INACTIVE,
        ContextActivity::<LocalInput>::INACTIVE,
    )
}
pub fn player_ctx_active() -> impl Bundle {
    (
        ContextActivity::<ModalInput>::INACTIVE,
        ContextActivity::<PlayerInput>::ACTIVE,
        ContextActivity::<LocalInput>::ACTIVE,
    )
}
