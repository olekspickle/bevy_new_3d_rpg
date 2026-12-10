//! A loading screen during which game assets are loaded.
//! This reduces stuttering, especially for audio on Wasm.

use super::*;

mod preload_assets;
mod shader_compilation;
mod spawn_level;

pub(super) fn plugin(app: &mut App) {
    app.add_sub_state::<LoadingScreen>();
    app.add_plugins((
        shader_compilation::plugin,
        preload_assets::plugin,
        spawn_level::plugin,
    ));
}

/// The game's main screen states.
#[derive(SubStates, Debug, Hash, PartialEq, Eq, Clone, Default)]
#[source(Screen = Screen::Loading)]
pub(crate) enum LoadingScreen {
    #[default]
    Assets,
    Shaders,
    Level,
}
