//! Local, disposable game library. The fixture processes never start a real game.
use chrono::{TimeDelta, Utc};
use galgame_core::{
    db::{Config, Game, settings::StorageProvider},
    plugin::{ExecuteGameConfig, ExecutePhase, PluginInstance},
};
use std::{fs, io, path::Path, time::Duration};

const COVERS: [&[u8]; 8] = [
    include_bytes!("../assets/demo/cover-0.jpg"),
    include_bytes!("../assets/demo/cover-1.jpg"),
    include_bytes!("../assets/demo/cover-2.jpg"),
    include_bytes!("../assets/demo/cover-3.jpg"),
    include_bytes!("../assets/demo/cover-4.jpg"),
    include_bytes!("../assets/demo/cover-5.jpg"),
    include_bytes!("../assets/demo/cover-6.jpg"),
    include_bytes!("../assets/demo/cover-7.jpg"),
];

const FIXTURE_PROGRAM: &str = "galgame-demo-game";

pub fn is_game_process() -> bool {
    std::env::args_os().next().is_some_and(|arg| {
        Path::new(&arg).file_stem().and_then(|name| name.to_str()) == Some(FIXTURE_PROGRAM)
    })
}

pub fn run_game() -> io::Result<()> {
    fs::create_dir_all("save")?;
    fs::write("save/progress.txt", "Chapter 2 — demo game\n")?;
    std::thread::sleep(Duration::from_secs(3));
    Ok(())
}

pub fn seed(root: &Path, executable: &Path) -> io::Result<Config> {
    let mut config = Config::default();
    config.settings.launch.precision_mode = false;
    config.settings.storage.provider = StorageProvider::Local;
    let remote = root.join("cloud");
    fs::create_dir_all(&remote)?;
    config.settings.storage.local.path = remote.display().to_string();
    let filename = format!("{FIXTURE_PROGRAM}{}", std::env::consts::EXE_SUFFIX);
    #[cfg(windows)]
    let program = {
        let path = root.join(&filename);
        if fs::hard_link(executable, &path).is_err() {
            fs::copy(executable, &path)?;
        }
        path
    };
    for (index, sample) in crate::ui::sample_catalog().games.into_iter().enumerate() {
        let room = root.join("games").join(sample.id.to_string());
        let saves = room.join("save");
        fs::create_dir_all(&saves)?;
        fs::write(saves.join("progress.txt"), "Chapter 1 — demo game\n")?;
        let cover = room.join("cover.jpg");
        fs::write(&cover, COVERS[index])?;
        let fixture = room.join(&filename);
        #[cfg(unix)]
        std::os::unix::fs::symlink(executable, &fixture)?;
        #[cfg(windows)]
        fs::hard_link(&program, &fixture)?;
        let plugins = if index == 0 {
            // A safe, portable fixture command to exercise an actual plugin hook.
            let command =
                if cfg!(windows) { "cmd /c echo demo-plugin" } else { "echo demo-plugin" };
            vec![PluginInstance::Execute {
                config: ExecuteGameConfig {
                    on: ExecutePhase::BeforeGameStart,
                    cmd: command.into(),
                    ..Default::default()
                },
            }]
        } else {
            Vec::new()
        };
        config.games.push(Game {
            id: sample.id,
            name: sample.name,
            added_time: Utc::now(),
            excutable_path: Some(fixture.display().to_string()),
            image_url: Some(cover.display().to_string()),
            save_paths: vec![saves.display().to_string()],
            use_time: TimeDelta::seconds(sample.use_time.0),
            last_played_time: sample
                .last_played_time
                .as_deref()
                .and_then(|date| date.parse().ok()),
            daily_playtime: sample.daily_playtime,
            plugins,
            ..Default::default()
        });
    }
    Ok(config)
}
