mod catalog;
mod icons;
mod ui;

use plico_desktop::{Source, WindowOptions};
use snafu::{ResultExt, Snafu};
use std::path::PathBuf;

#[derive(usage_rs::Cli)]
#[usage(
    bin = "galgamemanager-plico",
    about = "Native GalgameManager UI preview",
    version
)]
struct Args {
    /// Load a GalgameManager TOML catalog in read-only mode.
    #[usage(long)]
    config: Option<PathBuf>,
    /// Show a local sample catalog.
    #[usage(long)]
    demo: bool,
}

#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("could not read {}: {source}", path.display()))]
    ConfigRead {
        path: PathBuf,
        source: std::io::Error,
    },
    #[snafu(display("could not parse {}: {source}", path.display()))]
    ConfigParse {
        path: PathBuf,
        source: toml::de::Error,
    },
    #[snafu(display("could not open GalgameManager: {source}"))]
    Window { source: plico_desktop::DesktopError },
}

fn main() -> Result<(), Error> {
    let args = Args::parse();
    let path = args.config.clone().or_else(catalog::default_config);
    let catalog = if args.demo {
        ui::sample_catalog()
    } else if let Some(path) = &path {
        match std::fs::read_to_string(path) {
            Ok(contents) => catalog::parse(&contents).context(ConfigParseSnafu { path })?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && args.config.is_none() => {
                Default::default()
            },
            Err(source) => {
                return Err(Error::ConfigRead {
                    path: path.clone(),
                    source,
                });
            },
        }
    } else {
        Default::default()
    };
    let view = ui::Manager::new(catalog, path.as_deref());
    plico_desktop::run_source(
        Source::new(view),
        WindowOptions::new()
            .title("GalgameManager")
            .initial_inner_size(1040, 750)
            .min_inner_size(620, 520),
    )
    .context(WindowSnafu)
}
