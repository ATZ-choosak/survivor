//! The game: one plugin per feature, assembled by [`GamePlugin`].

#[cfg(feature = "dev")]
mod debug;

use bevy::prelude::*;

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Survivor".into(),
                ..default()
            }),
            ..default()
        }));

        #[cfg(feature = "dev")]
        app.add_plugins(debug::DebugPlugin);

        app.add_systems(Startup, spawn_camera);
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn(Camera3d::default());
}
