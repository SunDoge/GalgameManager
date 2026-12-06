//! Local, disposable game library. The fixture processes never start a real game.
use std::{fs, io, path::Path, time::Duration};

use chrono::{DateTime, Days, Local, TimeDelta, Utc};
use galgame_core::{
    db::{Config, Game, settings::StorageProvider},
    plugin::{ExecuteGameConfig, ExecutePhase, PluginInstance},
};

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

pub const DEFAULT_GAME_COUNT: u32 = 2048;

include!(concat!(env!("OUT_DIR"), "/demo_covers.rs"));

const FIXTURE_PROGRAM: &str = "galgame-demo-game";
const HISTORY_DAYS: u64 = 4 * 365;
const SESSION_OFFSETS: [u64; 4] = [0, 2, 6, 13];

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

pub fn seed(root: &Path, executable: &Path, count: u32) -> io::Result<Config> {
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
    let now = Utc::now();
    let mut samples = crate::ui::sample_catalog().games.into_iter();
    let covers = prepare_covers(root, count as usize)?;
    for id in 0..count {
        let sample = samples.next().unwrap_or_else(|| generated_game(id, now));
        let room = root.join("games").join(id.to_string());
        let saves = room.join("save");
        fs::create_dir_all(&saves)?;
        fs::write(saves.join("progress.txt"), "Chapter 1 — demo game\n")?;
        let fixture = room.join(&filename);
        #[cfg(unix)]
        std::os::unix::fs::symlink(executable, &fixture)?;
        #[cfg(windows)]
        fs::hard_link(&program, &fixture)?;
        let plugins = if id == 0 {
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
            added_time: now,
            excutable_path: Some(fixture.display().to_string()),
            image_url: Some(covers[cover_index(id as usize)].clone()),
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

fn cover_index(index: usize) -> usize {
    if index < COVERS.len() {
        index
    } else {
        COVERS.len() + (index - COVERS.len()) % (LARGE_COVERS.len() * COVERS.len())
    }
}

fn prepare_covers(root: &Path, count: usize) -> io::Result<Vec<String>> {
    let directory = root.join("covers");
    fs::create_dir_all(&directory)?;
    COVERS
        .into_iter()
        .chain(LARGE_COVERS.into_iter().flatten())
        .take(count)
        .enumerate()
        .map(|(index, bytes)| {
            let path = directory.join(format!("{index}.jpg"));
            fs::write(&path, bytes)?;
            Ok(path.display().to_string())
        })
        .collect()
}

fn generated_game(id: u32, now: DateTime<Utc>) -> crate::catalog::Game {
    let today = now.with_timezone(&Local).date_naive();
    // A coprime stride distributes neighboring games across the history window.
    let latest = u64::from(id) * 379 % HISTORY_DAYS;
    let daily_playtime = SESSION_OFFSETS
        .into_iter()
        .map(|offset| {
            let day = today
                .checked_sub_days(Days::new(latest + offset))
                .unwrap_or(today);
            let seconds = 600 + (id % 91 * 193 + offset as u32 * 463) % 7200;
            (day.to_string(), seconds)
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    crate::catalog::Game {
        id,
        name: format!("Demo {id:04}"),
        use_time: (daily_playtime.values().copied().map(i64::from).sum(), 0),
        last_played_time: Some((now - TimeDelta::days(latest as i64)).to_rfc3339()),
        daily_playtime,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanded_demo_creates_large_covers_and_daily_records() {
        let root = tempfile::tempdir().unwrap();
        let executable = root.path().join("launcher");
        fs::write(&executable, b"fixture").unwrap();
        let config = seed(root.path(), &executable, 41).unwrap();

        assert_eq!(config.games.len(), 41);
        assert_eq!(config.games[0].name, "星海来信");
        let last = &config.games[8];
        assert_eq!(last.id, 8);
        assert_eq!(last.daily_playtime.len(), SESSION_OFFSETS.len());
        let path = last.image_url.as_deref().unwrap();
        assert_eq!(fs::read(path).unwrap(), LARGE_COVERS[0][0]);
        assert_eq!(config.games[40].image_url, last.image_url);
        assert_eq!(
            fs::read_dir(root.path().join("covers")).unwrap().count(),
            40
        );
    }

    #[test]
    fn generated_playtime_stays_sparse_at_default_library_size() {
        let now: DateTime<Utc> = "2026-12-01T12:00:00Z".parse().unwrap();
        let today = now.with_timezone(&Local).date_naive().to_string();
        let mut sessions_by_day = std::collections::BTreeMap::new();
        for id in COVERS.len() as u32..DEFAULT_GAME_COUNT {
            for date in generated_game(id, now).daily_playtime.into_keys() {
                *sessions_by_day.entry(date).or_insert(0) += 1;
            }
        }
        assert_eq!(sessions_by_day.keys().last(), Some(&today));
        assert!(sessions_by_day.len() >= HISTORY_DAYS as usize);
        assert!(sessions_by_day.values().all(|&sessions| sessions <= 8));
    }
}
