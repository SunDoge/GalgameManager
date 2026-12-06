mod backend;
mod catalog;
mod config_sync;
mod covers;
mod demo;
mod icons;
mod thumbnails;
mod ui;

use std::{num::NonZeroU32, path::PathBuf};

use plico_desktop::{Source, WindowOptions};
use snafu::{ResultExt, Snafu};

#[derive(usage_rs::Cli)]
#[usage(bin = "galgamemanager-plico", about = "Native GalgameManager", version)]
struct Args {
    /// Import a GalgameManager configuration into a new profile.
    #[usage(long)]
    config: Option<PathBuf>,
    /// Store the native library, cache, and archives in this directory.
    #[usage(long)]
    profile: Option<PathBuf>,
    /// Use a disposable library with fictional covers and executable fixtures.
    #[usage(long)]
    demo: bool,
    /// Override the number of games in the demo.
    #[usage(long)]
    demo_games: Option<NonZeroU32>,
}

#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("could not prepare the game library: {source}"))]
    Profile { source: std::io::Error },
    #[snafu(display("game library error: {source}"))]
    Backend { source: galgame_core::error::Error },
    #[snafu(display("could not open GalgameManager: {source}"))]
    Window { source: plico_desktop::DesktopError },
}

fn main() -> Result<(), Error> {
    if demo::is_game_process() {
        return demo::run_game().context(ProfileSnafu);
    }
    let args = Args::parse();
    let demo = args.demo || args.demo_games.is_some();
    let demo_games = args
        .demo_games
        .map_or(demo::DEFAULT_GAME_COUNT, NonZeroU32::get);
    let original = catalog::default_config();
    let temp = if demo { Some(tempfile::tempdir().context(ProfileSnafu)?) } else { None };
    let root = if let Some(temp) = &temp {
        temp.path().canonicalize().context(ProfileSnafu)?
    } else if let Some(profile) = args.profile {
        profile
    } else {
        home::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".config/GalgameManager-plico")
    };
    let seed = if demo {
        let executable = std::env::current_exe().context(ProfileSnafu)?;
        Some(demo::seed(&root, &executable, demo_games).context(ProfileSnafu)?)
    } else {
        None
    };
    let import = if demo { None } else { args.config.or_else(|| original.filter(|p| p.is_file())) };
    let backend =
        backend::Backend::start(root.clone(), import.as_deref(), seed).context(BackendSnafu)?;
    let catalog = backend.catalog().context(BackendSnafu)?;
    let mut view = ui::Manager::new(catalog, Some(&root.join("config.toml")));
    if demo {
        view.isolate_demo_thumbnails();
    }
    view.connect(backend);
    let title = if demo {
        format!("GalgameManager · Demo ({demo_games})")
    } else {
        "GalgameManager".into()
    };
    let options = WindowOptions::new()
        .title(title)
        .initial_inner_size(1040, 750)
        .min_inner_size(620, 520);
    let mut event_loop = plico_desktop::EventLoopOptions::default();
    if !demo && let Some((client, extension)) = tray() {
        view.connect_tray(client);
        event_loop.extensions.push(Box::new(extension));
    }
    plico_desktop::run_windows(vec![(Box::new(Source::new(view)), options)], event_loop)
        .context(WindowSnafu)?;
    Ok(())
}

fn tray() -> Option<(
    plico_desktop::desktop::DesktopClient,
    plico_desktop::desktop::DesktopExtension,
)> {
    use plico_desktop::desktop::{DesktopOptions, MenuAction, TrayImage, TrayItem, integration};
    let image = image::load_from_memory(include_bytes!("../../src-tauri/icons/32x32.png"))
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    let item = |id: &str, label: &str, action| TrayItem::Action {
        id: id.into(),
        label: label.into(),
        action,
    };
    integration(DesktopOptions {
        app_id: "com.absx.galgamemanager.plico".into(),
        title: "GalgameManager".into(),
        window: plico_desktop::initial_window_resource_key(0),
        image: TrayImage {
            rgba: image.into_raw(),
            width,
            height,
            macos_template: false,
        },
        menu: vec![
            item("show", "Show GalgameManager", MenuAction::ShowWindow),
            item("upload", "Upload configuration", MenuAction::Emit),
            TrayItem::Separator,
            item("quit", "Quit", MenuAction::Exit),
        ],
        close_to_tray: true,
        notifications_enabled: true,
    })
    .ok()
}
