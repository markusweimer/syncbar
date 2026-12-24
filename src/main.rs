#![deny(unsafe_code)]

mod api;
mod app;
mod daemon;
mod instance;
mod tray;
mod ui;

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("syncthing_native=debug".parse().unwrap()),
        )
        .init();

    iced::daemon(app::init, app::update, app::view)
        .title(|state: &app::State, window: iced::window::Id| {
            if Some(window) == state.device_info_window {
                "This Device — Syncthing".to_string()
            } else {
                "Syncthing".to_string()
            }
        })
        .subscription(app::subscription)
        .run()
}
