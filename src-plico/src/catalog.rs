use easy_strfmt::strfmt;
use indexmap::IndexMap;
use plico::ImageAsset;
use serde::Deserialize;
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Catalog {
    pub games: Vec<Game>,
    pub(crate) devices: Vec<Device>,
    pub settings: Settings,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Game {
    pub id: u32,
    pub name: String,
    pub excutable_path: Option<String>,
    pub image_url: Option<String>,
    pub(crate) image_sha256: Option<String>,
    pub save_paths: Vec<String>,
    pub use_time: (i64, u32),
    pub last_played_time: Option<String>,
    pub cover_color: Option<String>,
    pub daily_playtime: std::collections::BTreeMap<String, u32>,
    #[serde(skip)]
    pub cover: Option<ImageAsset>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct Device {
    pub name: String,
    uid: String,
    pub variables: IndexMap<String, String>,
}

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub appearance: Appearance,
    pub launch: Launch,
    pub storage: Storage,
    pub config_daily_backup: bool,
    pub auto_check_update: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            launch: Launch::default(),
            storage: Storage::default(),
            config_daily_backup: true,
            auto_check_update: true,
        }
    }
}

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Launch {
    pub precision_mode: bool,
    pub daily_stat: bool,
}

impl Default for Launch {
    fn default() -> Self {
        Self {
            precision_mode: true,
            daily_stat: true,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Storage {
    pub provider: StorageProvider,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StorageProvider {
    #[default]
    None,
    Local,
    WebDav,
    S3,
}

impl StorageProvider {
    pub fn selection(&self) -> usize {
        match self {
            Self::None => 0,
            Self::Local => 1,
            Self::WebDav => 2,
            Self::S3 => 3,
        }
    }
    pub fn from_selection(value: usize) -> Self {
        [Self::None, Self::Local, Self::WebDav, Self::S3]
            .into_iter()
            .nth(value)
            .unwrap_or_default()
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub language: String,
    pub theme: String,
}

pub fn default_config() -> Option<PathBuf> {
    home::home_dir().map(|home| home.join(".config/GalgameManager/config.toml"))
}

#[cfg(test)]
pub fn parse(contents: &str) -> Result<Catalog, toml::de::Error> {
    toml::from_str(contents)
}

impl Catalog {
    pub fn cover_paths(&self, base: &Path) -> Vec<(u32, Vec<PathBuf>)> {
        let machine = machine_uid::get().ok();
        let empty = IndexMap::new();
        let variables = self
            .devices
            .iter()
            .find(|device| Some(device.uid.as_str()) == machine.as_deref())
            .map_or(&empty, |device| &device.variables);
        let cache = home::home_dir().map(|home| home.join(".cache/GalgameManager/images"));
        self.games
            .iter()
            .filter_map(|game| {
                let mut paths = Vec::new();
                if let Some(hash) = game.image_sha256.as_deref()
                    && hash.len() == 64
                    && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
                    && let Some(cache) = &cache
                {
                    paths.push(cache.join(hash));
                }
                if let Some(url) = game
                    .image_url
                    .as_deref()
                    .and_then(|url| strfmt(url, variables).ok())
                    && !url.contains("://")
                {
                    let path = url
                        .strip_prefix("~/")
                        .and_then(|relative| home::home_dir().map(|home| home.join(relative)))
                        .unwrap_or_else(|| base.join(url));
                    paths.push(path);
                }
                (!paths.is_empty()).then_some((game.id, paths))
            })
            .collect()
    }
}

pub fn read_cover(paths: &[PathBuf]) -> Option<ImageAsset> {
    const MAX_BYTES: u64 = 8 * 1024 * 1024;
    paths.iter().find_map(|path| {
        if !path.metadata().ok()?.is_file() {
            return None;
        }
        let mut bytes = Vec::new();
        File::open(path)
            .ok()?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        (bytes.len() as u64 <= MAX_BYTES && !bytes.is_empty())
            .then(|| ImageAsset::from_bytes(&bytes))
    })
}

pub fn duration(seconds: i64) -> String {
    let minutes = seconds.max(0) / 60;
    format!("{}h {:02}m", minutes / 60, minutes % 60)
}
