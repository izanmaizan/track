#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod area;
mod ask;
mod bridge;
mod files;
mod host;
mod mcp;
mod search;
mod settings;
mod surface;
mod ui;

use anyhow::Context as _;
use egui_winit::winit::event_loop::EventLoop;
#[cfg(target_os = "linux")]
use track_linux as platform;
#[cfg(target_os = "macos")]
use track_macos as platform;
#[cfg(target_os = "windows")]
use track_windows as platform;

fn main() -> anyhow::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        return mcp::serve(&files::Files::new()?.assistant);
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn,track=info".into()),
        )
        .init();
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        report(panic);
        platform::show_problem(&format!("TRACK has to close because of a bug.\n\n{panic}"));
    }));
    let event_loop = EventLoop::<app::AppEvent>::with_user_event()
        .build()
        .context("could not connect to the window system")?;
    let mut app = app::App::new(event_loop.create_proxy())?;
    event_loop.run_app(&mut app)?;
    Ok(())
}
