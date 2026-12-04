use crate::backend::{Inbox, Message};
use galgame_core::{
    bindings,
    db::{CONFIG, settings::Settings},
    host::{Host, tasks},
    sync::UploadConfigStatus,
    update::UpdateStatus,
};
use serde_json::Value;
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{Mutex, watch},
    time::sleep,
};

#[derive(Clone)]
struct SyncClient {
    host: Host,
    inbox: Inbox,
    active: Arc<Mutex<()>>,
}

impl SyncClient {
    async fn config(&self, upload: bool, safe: bool, automatic: bool) {
        let _active = self.active.lock().await;
        let message = if upload {
            bindings::upload_config(self.host.clone(), safe)
                .await
                .map(|state| match state {
                    UploadConfigStatus::Uploaded => Some("Configuration uploaded"),
                    UploadConfigStatus::LocalClean if automatic => None,
                    UploadConfigStatus::LocalClean => Some("No local changes to upload"),
                    UploadConfigStatus::Conflict => {
                        Some("Configuration conflict: remote has newer changes")
                    },
                })
        } else {
            bindings::apply_remote_config(self.host.clone(), safe)
                .await
                .map(|(old_config, remote_is_missing)| match (old_config.is_some(), remote_is_missing) {
                    (true, _) => {
                        self.inbox.send(Message::RemoteConfigApplied);
                        Some("Remote configuration applied")
                    },
                    (_, true) if automatic => None,
                    (_, true) => Some("Remote configuration was not found"),
                    _ if automatic => None,
                    _ => Some("No remote configuration applied. Check for newer or unsynced local changes."),
                })
        };
        match message {
            Ok(Some(text)) => self.inbox.send(Message::Status(text.into())),
            Err(error) => self.inbox.send(Message::Status(error.to_string())),
            Ok(None) => {},
        }
    }
}

pub(crate) struct ConfigSync {
    client: SyncClient,
    schedule: watch::Sender<u32>,
    background: Option<tasks::JoinHandle<()>>,
}

impl ConfigSync {
    fn interval(settings: &Settings) -> u32 {
        if settings.storage.is_not_set() { 0 } else { settings.auto_sync_interval }
    }

    pub(crate) fn schedule() -> (watch::Sender<u32>, watch::Receiver<u32>) {
        watch::channel(Self::interval(&CONFIG.lock().settings))
    }

    pub(crate) fn update_schedule(schedule: &watch::Sender<u32>, config: &Value) {
        let interval = if config["settings"]["storage"]["provider"].as_str() == Some("none") {
            0
        } else {
            config["settings"]["autoSyncInterval"]
                .as_u64()
                .and_then(|interval| u32::try_from(interval).ok())
                .unwrap_or(0)
        };
        Self::publish(schedule, interval);
    }

    fn publish(schedule: &watch::Sender<u32>, interval: u32) {
        schedule.send_if_modified(|previous| {
            if *previous == interval {
                return false;
            }
            *previous = interval;
            true
        });
    }

    pub(crate) fn new(
        schedule: watch::Sender<u32>,
        mut updates: watch::Receiver<u32>,
        host: Host,
        inbox: Inbox,
        demo: bool,
    ) -> Self {
        let client = SyncClient {
            host,
            inbox,
            active: Default::default(),
        };
        let background = (!demo).then(|| {
            let client = client.clone();
            tasks::spawn(async move {
                let storage_configured = !CONFIG.lock().settings.storage.is_not_set();
                if storage_configured {
                    client.config(false, true, true).await;
                }
                let should_check_update = CONFIG.lock().settings.auto_check_update;
                if should_check_update {
                    let inbox = client.inbox.clone();
                    tasks::spawn(async move { check_update(&inbox, true).await });
                }
                loop {
                    let interval = *updates.borrow_and_update();
                    if interval == 0 {
                        if updates.changed().await.is_err() {
                            break;
                        }
                        continue;
                    }
                    tokio::select! {
                        biased;
                        changed = updates.changed() => {
                            if changed.is_err() {
                                break;
                            }
                        },
                        () = sleep(Duration::from_secs(interval.into())) => {
                            client.config(true, true, true).await;
                        },
                    }
                }
            })
        });
        Self {
            client,
            schedule,
            background,
        }
    }

    pub(crate) fn refresh_schedule(&self) {
        Self::publish(&self.schedule, Self::interval(&CONFIG.lock().settings));
    }

    pub(crate) fn run(&self, upload: bool, safe: bool) {
        let client = self.client.clone();
        tasks::spawn(async move { client.config(upload, safe, false).await });
    }

    pub(crate) fn stop(&self) {
        if let Some(background) = &self.background {
            background.abort();
        }
    }
}

pub(crate) async fn check_update(inbox: &Inbox, automatic: bool) {
    let message = match bindings::check_update().await {
        Ok(UpdateStatus::UpToDate { .. }) if automatic => return,
        Ok(UpdateStatus::UpToDate { current }) => format!("GalgameManager {current} is up to date"),
        Ok(UpdateStatus::Available {
            latest_version,
            url,
            ..
        }) => {
            format!("GalgameManager {latest_version} is available · {url}")
        },
        Err(_) if automatic => return,
        Err(error) => error.to_string(),
    };
    inbox.send(Message::Status(message));
}
