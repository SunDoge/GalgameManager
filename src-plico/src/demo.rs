//! Local, disposable game library. The fixture processes never start a real game.
use std::{
    fs,
    io::{self, Write},
    path::Path,
    time::Duration,
};

use chrono::{DateTime, Datelike, Days, TimeDelta, Utc};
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

const COVER_VARIANTS: usize = 4;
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
    let mut large_covers: [[Option<Vec<u8>>; COVER_VARIANTS]; COVERS.len()] = Default::default();
    for id in 0..count {
        let sample = samples.next().unwrap_or_else(|| generated_game(id, now));
        let room = root.join("games").join(id.to_string());
        let saves = room.join("save");
        fs::create_dir_all(&saves)?;
        fs::write(saves.join("progress.txt"), "Chapter 1 — demo game\n")?;
        let cover = room.join("cover.jpg");
        let slot = id as usize % COVERS.len();
        if id < COVERS.len() as u32 {
            fs::write(&cover, COVERS[slot])?;
        } else {
            let variant = (id as usize / COVERS.len() - 1) % COVER_VARIANTS;
            let large_cover = match &mut large_covers[slot][variant] {
                Some(cover) => cover,
                vacant => {
                    vacant.insert(upscale_cover(COVERS[slot], variant).map_err(io::Error::other)?)
                },
            };
            write_distinct_cover(&cover, large_cover, id)?;
        }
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

fn generated_game(id: u32, now: DateTime<Utc>) -> crate::catalog::Game {
    let today = now.date_naive();
    let latest = id % today.day().min(14);
    let daily_playtime = (0..12)
        .map(|week| {
            let offset = latest + week * (7 + id % 13);
            let day = today
                .checked_sub_days(Days::new(u64::from(offset)))
                .unwrap_or(today);
            let seconds = 600 + (id % 91 * 193 + week * 463) % 7200;
            (day.to_string(), seconds)
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    crate::catalog::Game {
        id,
        name: format!("Demo {id:04}"),
        use_time: (daily_playtime.values().copied().map(i64::from).sum(), 0),
        last_played_time: Some((now - TimeDelta::days(i64::from(latest))).to_rfc3339()),
        daily_playtime,
        ..Default::default()
    }
}

fn upscale_cover(source: &[u8], variant: usize) -> image::ImageResult<Vec<u8>> {
    use image::{ImageFormat, codecs::jpeg::JpegEncoder, imageops::FilterType};
    let image = image::load_from_memory_with_format(source, ImageFormat::Jpeg)?;
    // Crop once per variant so adjacent pages vary without encoding every entry.
    let (width, height) = (image.width(), image.height());
    let image = match variant {
        1 => image.crop_imm(0, 0, width * 3 / 4, height * 3 / 4),
        2 => image.crop_imm(width / 4, height / 4, width * 3 / 4, height * 3 / 4),
        3 => image.crop_imm(width / 8, height / 8, width * 3 / 4, height * 3 / 4),
        _ => image,
    };
    let image = image
        .resize_exact(1536, 2048, FilterType::Triangle)
        .into_rgb8();
    let mut output = Vec::new();
    JpegEncoder::new_with_quality(&mut output, 88).encode_image(&image)?;
    Ok(output)
}

fn write_distinct_cover(path: &Path, source: &[u8], id: u32) -> io::Result<()> {
    let mut file = fs::File::create(path)?;
    // A valid JPEG comment gives each game a cold cache key without re-encoding the artwork.
    file.write_all(&source[..2])?;
    file.write_all(&[0xff, 0xfe, 0x00, 0x06])?;
    file.write_all(&id.to_be_bytes())?;
    file.write_all(&source[2..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanded_demo_creates_large_covers_and_daily_records() {
        let root = tempfile::tempdir().unwrap();
        let executable = root.path().join("launcher");
        fs::write(&executable, b"fixture").unwrap();
        let config = seed(root.path(), &executable, 9).unwrap();

        assert_eq!(config.games.len(), 9);
        assert_eq!(config.games[0].name, "星海来信");
        let last = &config.games[8];
        assert_eq!(last.id, 8);
        assert_eq!(last.daily_playtime.len(), 12);
        let path = last.image_url.as_deref().unwrap();
        assert_eq!(image::image_dimensions(path).unwrap(), (1536, 2048));
        assert_eq!(&fs::read(path).unwrap()[2..10], &[
            0xff, 0xfe, 0, 6, 0, 0, 0, 8
        ]);
    }
}
