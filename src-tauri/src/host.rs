//! Services the game launcher needs from its desktop host.
use std::{
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

use serde::Serialize;
use serde_json::Value;

use crate::error::Result;

type EventSink = dyn Fn(&str, Value) -> Result<()> + Send + Sync;

#[derive(Clone)]
pub struct Host {
    local_data: Arc<PathBuf>,
    events: Arc<EventSink>,
    refresh_locale: Arc<dyn Fn() + Send + Sync>,
}

impl Host {
    pub fn new(
        local_data: PathBuf,
        events: impl Fn(&str, Value) -> Result<()> + Send + Sync + 'static,
    ) -> Self {
        Self {
            local_data: Arc::new(local_data),
            events: Arc::new(events),
            refresh_locale: Arc::new(|| {}),
        }
    }

    pub fn local_data_dir(&self) -> &Path {
        self.local_data.as_path()
    }

    pub fn emit(&self, name: &str, payload: impl Serialize) -> Result<()> {
        (self.events)(name, serde_json::to_value(payload)?)
    }

    pub(crate) fn refresh_locale(&self) {
        (self.refresh_locale)();
    }

    #[cfg(feature = "tauri-app")]
    pub(crate) fn from_tauri(app: &tauri::AppHandle) -> Result<Self> {
        use tauri::{Emitter, Manager};
        let local_data = app.path().app_local_data_dir()?;
        let emitter = app.clone();
        let tray = app.clone();
        let mut host = Self::new(local_data, move |name, payload| {
            emitter.emit(name, payload)?;
            Ok(())
        });
        host.refresh_locale = Arc::new(move || crate::tray::refresh_menu(&tray));
        Ok(host)
    }
}

pub struct ProfilePaths {
    pub config: PathBuf,
    pub cache: PathBuf,
}

static PROFILE: OnceLock<ProfilePaths> = OnceLock::new();

/// Select a profile before starting services or reading configuration.
/// A process hosts a single profile.
pub fn set_profile(paths: ProfilePaths) -> std::result::Result<(), ProfilePaths> {
    PROFILE.set(paths)
}

pub(crate) fn profile() -> Option<&'static ProfilePaths> {
    PROFILE.get()
}

/// Set up the existing rotating logger for a native profile.
pub fn start_logging(dir: PathBuf) {
    if let Ok(handle) = crate::logging::init_logger(dir) {
        let _ = crate::logging::LOG_HANDLE.set(handle);
    }
}

pub fn flush_logs() {
    if let Some(handle) = crate::logging::LOG_HANDLE.get() {
        handle.flush();
    }
}

pub mod tasks {
    #[cfg(not(feature = "tauri-app"))]
    pub use native::{JoinHandle, spawn, spawn_blocking};
    #[cfg(feature = "tauri-app")]
    pub use tauri::async_runtime::{JoinHandle, spawn, spawn_blocking};

    pub(crate) fn is_finished<T>(handle: &JoinHandle<T>) -> bool {
        #[cfg(feature = "tauri-app")]
        let handle = handle.inner();
        handle.is_finished()
    }

    #[cfg(not(feature = "tauri-app"))]
    mod native {
        use std::{future::Future, sync::LazyLock};

        use tokio::runtime::Runtime;
        pub use tokio::task::JoinHandle;

        static RUNTIME: LazyLock<Runtime> =
            LazyLock::new(|| Runtime::new().expect("could not initialize game runtime"));

        pub fn spawn<F>(future: F) -> JoinHandle<F::Output>
        where
            F: Future + Send + 'static,
            F::Output: Send + 'static,
        {
            RUNTIME.spawn(future)
        }

        pub fn spawn_blocking<F, T>(work: F) -> JoinHandle<T>
        where
            F: FnOnce() -> T + Send + 'static,
            T: Send + 'static,
        {
            RUNTIME.spawn_blocking(work)
        }
    }
}
