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
        .title(|_: &app::State, _: iced::window::Id| "Syncthing".to_string())
        .subscription(app::subscription)
        .run()
}
