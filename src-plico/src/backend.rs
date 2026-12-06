use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
};

use galgame_core::{
    archive::ArchiveInfo,
    bindings::{self, GameEdit},
    db::{self, Config, ConfigPatch, saver::ConfigSaver},
    error::{Error, Result},
    host::{Host, ProfilePaths, tasks},
};
use plico_desktop::WakeCallback;
use serde_json::Value;

use crate::{
    catalog::{Catalog, Game},
    config_sync::ConfigSync,
    covers::Cover,
};

pub struct Backend {
    pub host: Host,
    messages: mpsc::Receiver<Message>,
    inbox: Inbox,
    config_sync: ConfigSync,
    _lock: fs::File,
}

#[derive(Clone)]
pub(crate) struct Inbox {
    tx: mpsc::Sender<Message>,
    wake: Arc<Mutex<Option<WakeCallback>>>,
    archive_busy: Arc<Mutex<std::collections::HashSet<u32>>>,
}

pub enum Message {
    CatalogChanged,
    RemoteConfigApplied,
    GameState(u32),
    Cover(u32, String, Cover),
    CoverSearch(u64, std::result::Result<Option<String>, String>),
    Status(String),
    Steam(Vec<galgame_core::steam::SteamGameEntry>),
    SteamCover(u32, Option<Cover>),
    Archives {
        id: u32,
        local: Vec<ArchiveInfo>,
        remote: Vec<ArchiveInfo>,
    },
}

pub enum SaveAction {
    List,
    Backup,
    Restore(String),
    Upload(String),
    Download(String),
    DeleteLocal(String),
    DeleteRemote(String),
    RenameLocal(String, String),
    RenameRemote(String, String),
}

impl Inbox {
    pub(crate) fn send(&self, event: Message) {
        if self.tx.send(event).is_ok()
            && let Ok(wake) = self.wake.lock()
            && let Some(wake) = wake.as_ref()
        {
            wake();
        }
    }
}

impl Backend {
    pub fn start(root: PathBuf, import: Option<&Path>, demo: Option<Config>) -> Result<Self> {
        fs::create_dir_all(&root)?;
        let root = root.canonicalize()?;
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("profile.lock"))?;
        lock.try_lock()
            .map_err(|error| Error::Cloned(format!("Profile is already in use: {error}")))?;
        let config = root.join("config.toml");
        if crate::catalog::default_config()
            .and_then(|path| path.parent().map(Path::to_owned))
            .and_then(|path| path.canonicalize().ok())
            .as_ref()
            == Some(&root)
        {
            return Err(Error::Cloned(
                "Choose a native profile separate from the Tauri configuration".into(),
            ));
        }
        if !config.exists()
            && let Some(source) = import
        {
            let bytes = fs::read(source)?;
            let mut temporary = tempfile::NamedTempFile::new_in(&root)?;
            std::io::Write::write_all(&mut temporary, &bytes)?;
            temporary
                .persist_noclobber(&config)
                .map_err(|error| error.error)?;
        }
        galgame_core::host::set_profile(ProfilePaths {
            config,
            cache: root.join("cache"),
        })
        .map_err(|_| Error::Cloned("Profile has already been set".into()))?;
        let is_demo = demo.is_some();
        if let Some(demo) = demo {
            demo.store()?;
        }
        galgame_core::host::start_logging(root.join("logs"));
        let (tx, messages) = mpsc::channel();
        let inbox = Inbox {
            tx,
            wake: Default::default(),
            archive_busy: Default::default(),
        };
        let events = inbox.clone();
        let (schedule, updates) = ConfigSync::schedule();
        let schedule_events = schedule.clone();
        let host = Host::new(root.join("data"), move |name, payload| {
            match name {
                "config://updated" => {
                    ConfigSync::update_schedule(&schedule_events, &payload);
                    events.send(Message::CatalogChanged);
                },
                "sync://failed" => {
                    if let Some(error) = payload["message"].as_str().or_else(|| payload.as_str()) {
                        events.send(Message::Status(error.to_owned()));
                    }
                },
                "toast://show" => {
                    if let Some(message) = payload["message"].as_str() {
                        events.send(Message::Status(message.to_owned()));
                    }
                },
                name if name.starts_with("game://") => {
                    if let Some(id) = name.rsplit('/').next().and_then(|id| id.parse().ok()) {
                        events.send(Message::GameState(id));
                    }
                },
                _ => {},
            }
            Ok(())
        });
        let _ = ConfigSaver::init(&host);
        let config_sync = ConfigSync::new(schedule, updates, host.clone(), inbox.clone(), is_demo);
        Ok(Self {
            host,
            messages,
            config_sync,
            inbox,
            _lock: lock,
        })
    }

    pub fn catalog(&self) -> Result<Catalog> {
        Ok(serde_json::from_value(serde_json::to_value(
            bindings::get_config()?,
        )?)?)
    }

    pub fn register_wake(&self, wake: WakeCallback) {
        *self.inbox.wake.lock().expect("wake lock poisoned") = Some(wake);
    }

    pub fn messages(&self) -> impl Iterator<Item = Message> + '_ {
        self.messages.try_iter()
    }

    pub fn is_running(&self, id: u32) -> bool {
        bindings::is_game_running(id)
    }

    pub fn launch(&self, id: u32) {
        let host = self.host.clone();
        let inbox = self.inbox.clone();
        tasks::spawn(async move {
            if let Err(error) = bindings::exec(host, id).await {
                inbox.send(Message::Status(error.to_string()));
            }
            inbox.send(Message::GameState(id));
        });
    }

    pub fn edit_game(&self, edit: GameEdit) -> Result<u32> {
        bindings::edit_game(&self.host, edit)
    }

    pub fn remove_game(&self, id: u32) -> Result<()> {
        bindings::remove_game(&self.host, id)
    }

    pub fn patch(&self, value: Value) -> Result<()> {
        let patch: ConfigPatch = serde_json::from_value(value)?;
        bindings::patch_config(self.host.clone(), patch)?;
        self.config_sync.refresh_schedule();
        Ok(())
    }

    pub fn update_config_field(
        &self,
        section: &str,
        key: &str,
        field: &str,
        value: Value,
    ) -> Result<()> {
        let config = serde_json::to_value(bindings::get_config()?)?;
        let mut entry = config[section][key].clone();
        entry[field] = value;
        let mut patch = Value::Object(Default::default());
        patch[section][key] = entry;
        self.patch(patch)
    }

    pub fn test_storage(&self, storage: db::settings::StorageConfig) {
        let host = self.host.clone();
        let inbox = self.inbox.clone();
        tasks::spawn(async move {
            let result = bindings::test_storage_connection(host, storage).await;
            inbox.send(Message::Status(
                result
                    .err()
                    .unwrap_or_else(|| "Storage connection verified".into()),
            ));
        });
    }

    pub fn sync_config(&self, upload: bool, safe: bool) {
        self.config_sync.run(upload, safe);
    }

    pub fn check_update(&self) {
        let inbox = self.inbox.clone();
        tasks::spawn(async move { crate::config_sync::check_update(&inbox, false).await });
    }

    pub fn save_action(&self, id: u32, action: SaveAction) {
        let host = self.host.clone();
        let inbox = self.inbox.clone();
        if !inbox
            .archive_busy
            .lock()
            .expect("archive lock poisoned")
            .insert(id)
        {
            inbox.send(Message::Status(
                "An archive operation is already running for this game".into(),
            ));
            return;
        }
        tasks::spawn(async move {
            let _operation = ArchiveOperation(inbox.archive_busy.clone(), id);
            let result = match action {
                SaveAction::List => Ok(()),
                SaveAction::Backup => bindings::archive(host.clone(), id).await.map(|_| ()),
                SaveAction::Restore(name) => bindings::extract(host.clone(), id, name).await,
                SaveAction::Upload(name) => bindings::upload_archive(host.clone(), id, name).await,
                SaveAction::Download(name) => bindings::pull_archive(host.clone(), id, name).await,
                SaveAction::DeleteLocal(name) => {
                    bindings::delete_local_archive(host.clone(), id, name)
                },
                SaveAction::DeleteRemote(name) => {
                    bindings::delete_archive(host.clone(), id, name).await
                },
                SaveAction::RenameLocal(name, replacement) => {
                    bindings::rename_local_archive(host.clone(), id, name, replacement)
                },
                SaveAction::RenameRemote(name, replacement) => {
                    bindings::rename_remote_archive(host.clone(), id, name, replacement).await
                },
            };
            if let Err(error) = result {
                inbox.send(Message::Status(error.to_string()));
            }
            match bindings::list_local_archive(host.clone(), id).await {
                Ok(local) => {
                    let has_remote = !db::CONFIG.lock().settings.storage.is_not_set();
                    let remote = if has_remote {
                        match bindings::list_archive(host, id).await {
                            Ok(archives) => archives,
                            Err(error) => {
                                inbox.send(Message::Status(error.to_string()));
                                Vec::new()
                            },
                        }
                    } else {
                        Vec::new()
                    };
                    inbox.send(Message::Archives { id, local, remote });
                },
                Err(error) => inbox.send(Message::Status(error.to_string())),
            }
        });
    }

    pub fn list_steam(&self) {
        let inbox = self.inbox.clone();
        tasks::spawn(async move {
            use galgame_core::steam::SteamListResult;
            match bindings::list_steam_games().await {
                Ok(SteamListResult::Games { games }) => inbox.send(Message::Steam(games)),
                Ok(SteamListResult::NotRunning) => {
                    inbox.send(Message::Steam(Vec::new()));
                    inbox.send(Message::Status("Start Steam before importing games".into()));
                },
                Err(error) => {
                    inbox.send(Message::Steam(Vec::new()));
                    inbox.send(Message::Status(error.to_string()));
                },
            };
        });
    }

    pub fn steam_cover(&self, game: &galgame_core::steam::SteamGameEntry) {
        let inbox = self.inbox.clone();
        let appid = game.appid;
        let url = game.cover_url.clone();
        tasks::spawn(async move {
            let cover = galgame_core::http::prepare_image(&url, None)
                .await
                .ok()
                .and_then(|key| Cover::find(&[galgame_core::http::IMAGE_CACHE_DIR.join(key)]));
            inbox.send(Message::SteamCover(appid, cover));
        });
    }

    pub fn import_steam(&self, game: galgame_core::steam::SteamGameEntry) -> Result<()> {
        if db::CONFIG.lock().games.iter().any(|entry| {
            entry
                .steam
                .as_ref()
                .is_some_and(|steam| steam.appid == game.appid)
        }) {
            return Err(Error::Cloned(
                "This Steam game is already in the library".into(),
            ));
        }
        bindings::edit_game(&self.host, GameEdit {
            playtime_minutes: None,
            dates: Default::default(),
            id: None,
            name: game.name,
            executable: Some(format!("steam://rungameid/{}", game.appid)),
            cover: Some(game.cover_url),
            save_paths: Vec::new(),
            plugins: None,
            steam: Some(galgame_core::steam::SteamInfo {
                appid: game.appid,
                install_dir: game.install_dir,
                exe_path: game.exe_path,
            }),
        })?;
        Ok(())
    }

    pub fn open_game_folder(&self, id: u32) {
        let inbox = self.inbox.clone();
        tasks::spawn(async move {
            if let Err(error) = bindings::open_game_dir(id).await {
                inbox.send(Message::Status(error.to_string()));
            }
        });
    }

    pub fn search_cover(&self, request: u64, name: String) {
        let inbox = self.inbox.clone();
        tasks::spawn(async move {
            let result = galgame_core::http::search_vn_cover(&name)
                .await
                .map_err(|error| error.to_string());
            inbox.send(Message::CoverSearch(request, result));
        });
    }

    pub fn cover(&self, game: &Game) {
        let Some(url) = game.image_url.clone() else {
            return;
        };
        self.cover_requester()(game.id, url);
    }

    pub fn cover_requester(&self) -> impl Fn(u32, String) + Send + use<> {
        let inbox = self.inbox.clone();
        move |id, url| {
            let inbox = inbox.clone();
            tasks::spawn(async move {
                let resolved = bindings::resolve_var(&url).unwrap_or_else(|_| url.clone());
                let path = if resolved.starts_with("https://") || resolved.starts_with("http://") {
                    let Ok(key) = galgame_core::http::prepare_image(&resolved, None).await else {
                        return;
                    };
                    galgame_core::http::IMAGE_CACHE_DIR.join(key)
                } else {
                    PathBuf::from(resolved)
                };
                if let Some(cover) = Cover::find(&[path]) {
                    inbox.send(Message::Cover(id, url, cover));
                }
            });
        }
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        self.config_sync.stop();
        let _ = galgame_core::exec::flush_running_playtime(&self.host);
        ConfigSaver::force_save_blocking("native_exit");
        galgame_core::host::flush_logs();
    }
}

struct ArchiveOperation(Arc<Mutex<std::collections::HashSet<u32>>>, u32);
impl Drop for ArchiveOperation {
    fn drop(&mut self) {
        if let Ok(mut active) = self.0.lock() {
            active.remove(&self.1);
        }
    }
}
