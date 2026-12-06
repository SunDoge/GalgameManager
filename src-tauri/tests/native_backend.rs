#![cfg(all(unix, not(feature = "tauri-app")))]

use std::{fs, os::unix::fs::PermissionsExt, sync::mpsc, time::Duration};

use app_lib::{
    archive::ArchiveAlgo,
    bindings::{self, GameEdit},
    db::{Config, Game, saver::ConfigSaver, settings::StorageProvider},
    host::{Host, ProfilePaths, set_profile, tasks},
    plugin::{ExecuteGameConfig, ExecutePhase, PluginInstance},
};

#[test]
fn disposable_library_launches_saves_syncs_and_restores() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let config_path = root.join("config.toml");
    assert!(
        set_profile(ProfilePaths {
            config: config_path.clone(),
            cache: root.join("cache")
        })
        .is_ok()
    );

    let executable = root.join("sample-game");
    let save_dir = root.join("save");
    let save_file = save_dir.join("slot.txt");
    let cloud = root.join("cloud");
    fs::create_dir_all(&save_dir).unwrap();
    fs::create_dir_all(&cloud).unwrap();
    fs::write(
        &executable,
        "#!/bin/sh\nprintf 'chapter 2' > save/slot.txt\nsleep 2\n",
    )
    .unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();

    let mut config = Config::default();
    config.settings.storage.provider = StorageProvider::Local;
    config.settings.storage.local.path = cloud.display().to_string();
    config.settings.launch.precision_mode = false;
    config.settings.archive.algorithm = ArchiveAlgo::Tar;
    config.games.push(Game {
        id: 1,
        name: "Fixture".into(),
        excutable_path: Some(executable.display().to_string()),
        save_paths: vec![save_dir.display().to_string()],
        plugins: vec![PluginInstance::Execute {
            config: ExecuteGameConfig {
                on: ExecutePhase::BeforeGameStart,
                cmd: "touch plugin-ran".into(),
                current_dir: root.display().to_string(),
                ..Default::default()
            },
        }],
        ..Default::default()
    });
    config.store().unwrap();

    let (tx, rx) = mpsc::channel();
    let host = Host::new(root.join("data"), move |name, _| {
        let _ = tx.send(name.to_owned());
        Ok(())
    });
    let _ = ConfigSaver::init(&host);
    let (done_tx, done_rx) = mpsc::channel();
    tasks::spawn({
        let host = host.clone();
        let save_file = save_file.clone();
        async move {
            let result: app_lib::error::Result<()> = async {
                bindings::exec(host.clone(), 1).await?;
                assert_eq!(fs::read_to_string(&save_file)?, "chapter 2");
                let game = bindings::get_config()?.games.remove(0);
                assert!(game.use_time.num_seconds() >= 1, "{:?}", game.use_time);
                assert!(game.daily_playtime.values().sum::<u32>() >= 1);

                let archive = bindings::archive(host.clone(), 1).await?;
                assert_eq!(
                    bindings::list_local_archive(host.clone(), 1).await?[0].name,
                    archive
                );
                bindings::upload_archive(host.clone(), 1, archive.clone()).await?;
                assert_eq!(
                    bindings::list_archive(host.clone(), 1).await?[0].name,
                    archive
                );
                bindings::delete_local_archive(host.clone(), 1, archive.clone())?;
                bindings::pull_archive(host.clone(), 1, archive.clone()).await?;
                // An existing TAR backup remains readable with SquashFS selected.
                app_lib::db::CONFIG.lock().settings.archive.algorithm = ArchiveAlgo::SquashfsZstd;
                fs::write(&save_file, "changed after backup")?;
                bindings::extract(host.clone(), 1, archive).await?;
                assert_eq!(fs::read_to_string(&save_file)?, "chapter 2");
                let compressed = bindings::archive(host.clone(), 1).await?;
                app_lib::db::CONFIG.lock().settings.archive.algorithm = ArchiveAlgo::Tar;
                fs::write(&save_file, "changed after compressed backup")?;
                bindings::extract(host.clone(), 1, compressed).await?;
                assert_eq!(fs::read_to_string(&save_file)?, "chapter 2");

                let added = chrono::DateTime::from_timestamp(1_000_000, 0).unwrap();
                bindings::edit_game(&host, GameEdit {
                    playtime_minutes: None,
                    dates: bindings::GameEditDates {
                        added: Some(added),
                        last_played: Some(None),
                    },
                    id: Some(1),
                    name: "Renamed".into(),
                    executable: game.excutable_path,
                    cover: None,
                    save_paths: game.save_paths,
                    plugins: None,
                    steam: None,
                })?;
                let renamed = bindings::get_config()?.games.remove(0);
                assert_eq!(renamed.name, "Renamed");
                assert_eq!(renamed.use_time, game.use_time);
                assert_eq!(renamed.added_time, added);
                assert!(renamed.last_played_time.is_none());
                assert_eq!(renamed.plugins.len(), 1);
                assert!(matches!(
                    bindings::upload_config(host.clone(), true).await?,
                    app_lib::sync::UploadConfigStatus::Uploaded
                ));
                let remote = bindings::get_remote_config(host.clone()).await?.unwrap();
                assert_eq!(remote.games[0].name, "Renamed");

                let day = chrono::NaiveDate::from_ymd_opt(2000, 1, 2).unwrap();
                bindings::set_daily_playtime(&host, 1, day, 75)?;
                let updated = bindings::get_config()?.games.remove(0);
                assert_eq!(updated.daily_playtime["2000-01-02"], 75);
                assert_eq!(
                    updated.use_time - renamed.use_time,
                    chrono::TimeDelta::seconds(75)
                );
                bindings::set_daily_playtime(&host, 1, day, 30)?;
                let updated = bindings::get_config()?.games.remove(0);
                assert_eq!(
                    updated.use_time - renamed.use_time,
                    chrono::TimeDelta::seconds(30)
                );
                let next_day = day.succ_opt().unwrap();
                bindings::set_daily_playtimes(&host, 1, [(day, 0), (next_day, 75)].into())?;
                let updated = bindings::get_config()?.games.remove(0);
                assert!(!updated.daily_playtime.contains_key("2000-01-02"));
                assert_eq!(updated.daily_playtime["2000-01-03"], 75);
                assert_eq!(
                    updated.use_time - renamed.use_time,
                    chrono::TimeDelta::seconds(75)
                );
                bindings::set_daily_playtime(&host, 1, next_day, 0)?;
                assert_eq!(bindings::get_config()?.games[0].use_time, renamed.use_time);
                bindings::clear_all_daily_playtime(host.clone())?;
                let stats_cleared = bindings::get_config()?.games.remove(0);
                assert!(stats_cleared.daily_playtime.is_empty());
                assert_eq!(stats_cleared.use_time, renamed.use_time);

                let cover_path = save_file.with_file_name("cover.png");
                image::RgbaImage::from_pixel(2, 2, image::Rgba([19, 86, 160, 255]))
                    .save(&cover_path)
                    .unwrap();
                let cover =
                    app_lib::http::prepare_image(&cover_path.display().to_string(), None).await?;
                assert!(app_lib::http::IMAGE_CACHE_DIR.join(cover).is_file());
                Ok(())
            }
            .await;
            let _ = done_tx.send(result);
        }
    });
    done_rx
        .recv_timeout(Duration::from_secs(30))
        .expect("backend fixture timed out")
        .unwrap();
    ConfigSaver::force_save_blocking("test_done");
    let events: Vec<_> = rx.try_iter().collect();
    assert!(events.iter().any(|event| event == "game://spawn/1"));
    assert!(events.iter().any(|event| event == "game://exit/1"));
    assert!(root.join("plugin-ran").exists());
    assert!(fs::read_to_string(config_path).unwrap().contains("Renamed"));
}
