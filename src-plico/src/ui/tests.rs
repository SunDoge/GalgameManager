use plico_desktop::testing::Tester;

use super::*;

#[test]
fn original_routes_and_edit_dialog_settle() {
    let mut catalog = sample_catalog();
    catalog.games.truncate(5);
    let mut ui = Tester::new(Manager::new(catalog, None), 1040, 750).unwrap();
    let [_, top, _, bottom] = ui.find("名称").unwrap().bounds;
    assert_eq!(bottom - top, CONTROL_H - 4.);
    ui.click("名称").unwrap();
    assert_eq!(ui.view().sort, 1);
    ui.click("时长").unwrap();
    assert_eq!(ui.view().sort, 3);
    ui.click("插件").unwrap();
    assert!(ui.view().page == Page::Plugins);
    ui.click("统计").unwrap();
    assert!(ui.view().page == Page::Statistics);
    ui.click("设置").unwrap();
    assert!(ui.view().page == Page::Settings);
    ui.click("外观").unwrap();
    let [_, top, _, bottom] = ui.find("浅色").unwrap().bounds;
    assert_eq!(bottom - top, CONTROL_H - 4.);
    ui.click("浅色").unwrap();
    assert!(!ui.view().dark);
    ui.press_at(48., 32.).unwrap();
    ui.release_at(48., 32.).unwrap();
    ui.click("点击添加游戏").unwrap();
    assert!(ui.view().modal.is_open());
    ui.advance(std::time::Duration::from_millis(250)).unwrap();
    ui.click("取消").unwrap();
    assert!(!ui.view().modal.is_open());
    ui.advance(std::time::Duration::from_millis(250)).unwrap();
    ui.resize(640, 540).unwrap();
    ui.click("统计").unwrap();
    assert!(ui.view().page == Page::Statistics);
}

#[test]
fn sorted_library_places_new_games_using_the_current_order() {
    let mut catalog = sample_catalog();
    catalog.games.truncate(2);
    catalog.games[0].name = "Zulu".into();
    catalog.games[1].name = "Bravo".into();

    let mut ui = Tester::new(Manager::new(catalog, None), 1040, 750).unwrap();
    ui.click("名称").unwrap();
    let order = |view: &mut Manager| {
        view.library_order
            .sorted(view.sort, &view.catalog.games)
            .unwrap()
            .to_vec()
    };
    assert_eq!(ui.update_view(order).unwrap(), [1, 0]);

    ui.click("点击添加游戏").unwrap();
    ui.advance(std::time::Duration::from_millis(250)).unwrap();
    ui.click("游戏名称").unwrap();
    ui.type_text("Alpha").unwrap();
    ui.click("保存更改").unwrap();
    ui.advance(std::time::Duration::from_millis(250)).unwrap();
    assert!(ui.has_text("Alpha"));
    assert_eq!(ui.update_view(order).unwrap(), [2, 1, 0]);
}

#[test]
fn compact_catalog_reads_without_requiring_other_fields() {
    let config = catalog::parse(
        r#"
        dbVersion = 7
        [[games]]
        id = 13
        name = "Sample"
        excutablePath = "game.exe"
        useTime = [122, 0]
        imageUrl = "cover.png"
        [games.dailyPlaytime]
        "2026-11-05" = 122

        [settings.storage]
        provider = "local"
        [settings.appearance]
        language = "en-US"
        theme = "light"
    "#,
    )
    .unwrap();
    assert_eq!(config.games[0].id, 13);
    assert_eq!(config.games[0].use_time.0, 122);
    assert_eq!(config.games[0].daily_playtime["2026-11-05"], 122);
    assert_eq!(config.cover_paths(Path::new("/fixture")), [(13, vec![
        Path::new("/fixture/cover.png").to_owned()
    ])]);
    let view = Manager::new(config, None);
    assert!(!view.chinese && !view.dark);
}

#[test]
fn startup_loads_local_cover_after_the_wake_callback_is_installed() {
    let profile = tempfile::tempdir().unwrap();
    let path = profile.path().join("cover.png");
    std::fs::write(&path, include_bytes!("../../../src-tauri/icons/32x32.png")).unwrap();
    let catalog = catalog::parse(
        r#"
        [[games]]
        id = 13
        name = "Sample"
        imageUrl = "cover.png"
        "#,
    )
    .unwrap();
    let mut manager = Manager::new(catalog, Some(&profile.path().join("config.toml")));
    assert!(manager.cover_updates.try_recv().is_err());
    assert!(manager.catalog.games[0].cover.is_none());

    let (wake_tx, wake_rx) = std::sync::mpsc::channel();
    manager.set_wake_callback(std::sync::Arc::new(move || {
        let _ = wake_tx.send(());
    }));
    wake_rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert!(manager.poll_updates());
    assert!(manager.catalog.games[0].cover.is_some());
}

#[test]
fn statistics_disabled_state_routes_to_game_settings() {
    let mut catalog = sample_catalog();
    catalog.settings.launch.daily_stat = false;
    let mut ui = Tester::new(Manager::new(catalog, None), 1040, 750).unwrap();
    ui.click("统计").unwrap();
    assert!(ui.view().page == Page::Statistics);
    ui.click("前往设置").unwrap();
    assert!(ui.view().page == Page::Settings);
    assert_eq!(ui.view().settings_tab, 1);
}

#[test]
fn plugins_expand_and_settings_tabs_switch() {
    let mut ui = Tester::new(Manager::new(sample_catalog(), None), 1040, 750).unwrap();
    ui.click("插件").unwrap();
    assert_eq!(ui.view().expanded_plugin, None);
    ui.click("执行外部命令").unwrap();
    assert_eq!(ui.view().expanded_plugin, Some(0));
    ui.click("执行外部命令").unwrap();
    assert_eq!(ui.view().expanded_plugin, None);

    ui.click("设置").unwrap();
    ui.click("设备").unwrap();
    assert_eq!(ui.view().settings_tab, 2);
    ui.click("外观").unwrap();
    assert_eq!(ui.view().settings_tab, 3);
    ui.click("通用").unwrap();
    assert_eq!(ui.view().settings_tab, 0);
}

#[test]
fn hovering_card_details_reveals_available_actions() {
    let mut catalog = sample_catalog();
    catalog.games.truncate(1);
    let mut ui = Tester::new(Manager::new(catalog, None), 1040, 750).unwrap();
    assert!(!ui.has_text("备份存档"));
    ui.move_pointer(240., 320.).unwrap();
    assert!(ui.has_text("备份存档"));
    assert!(ui.has_text("编辑游戏"));
    assert!(ui.has_text("存档管理"));
}

#[test]
fn year_statistics_aggregate_multiple_days_in_the_same_month() {
    let mut ui = Tester::new(Manager::new(sample_catalog(), None), 1040, 750).unwrap();
    ui.click("统计").unwrap();
    ui.click("年").unwrap();
    assert_eq!(ui.view().stat_range, 2);
    assert!(ui.has_text("20h 26m"));
}

fn mounted_fixture_titles(ui: &Tester<Manager>) -> usize {
    fn count(nodes: &[plico::ViewNode]) -> usize {
        nodes
            .iter()
            .map(|node| {
                usize::from(node.kind == plico::Kind::Text && node.text.starts_with("Fixture "))
                    + count(&node.children)
            })
            .sum()
    }

    count(&ui.declarations())
}

#[test]
fn cold_library_scrolls_while_cover_decoding_is_blocked() {
    use std::{sync::mpsc, time::Duration};

    use plico_renderer::{GesturePhase, Modifiers, Point, UiEvent, WheelDeltaMode, WheelEvent};

    let profile = tempfile::tempdir().unwrap();
    let path = profile.path().join("large-cover.png");
    image::RgbImage::from_pixel(1024, 1536, image::Rgb([20, 80, 140]))
        .save(&path)
        .unwrap();
    let catalog = Catalog {
        games: (0..4096)
            .map(|id| Game {
                id,
                name: format!("Fixture {id:04}"),
                cover: Cover::find(std::slice::from_ref(&path)),
                ..Game::default()
            })
            .collect(),
        ..Catalog::default()
    };
    let mut view = Manager::new(catalog, Some(&profile.path().join("config.toml")));
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (wake_tx, wake_rx) = mpsc::channel();
    let ui_thread = std::thread::current().id();
    let timeout = Duration::from_secs(10);
    let mut release = Some((started_tx, release_rx));
    view.cover_cache.start_with_hook(
        std::sync::Arc::new(move || {
            let _ = wake_tx.send(());
        }),
        move || {
            assert_ne!(std::thread::current().id(), ui_thread);
            if let Some((started, gate)) = release.take() {
                let _ = started.send(());
                let _ = gate.recv();
            }
        },
    );

    let mut ui = Tester::new(view, 780, 750).unwrap();
    started_rx.recv_timeout(timeout).unwrap();
    assert!(ui.has_text("Fixture 0000"));
    assert!(!ui.has_text("Fixture 0024"));
    assert!((1..=32).contains(&mounted_fixture_titles(&ui)));

    let wheel = |delta_y| {
        UiEvent::Wheel(WheelEvent {
            position: Point { x: 400., y: 385. },
            delta_x: 0.,
            delta_y,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::default(),
        })
    };
    for delta in [650., 1300., 1950.] {
        ui.dispatch_event(wheel(650.)).unwrap();
        assert!(
            ui.placed_nodes()
                .iter()
                .any(|node| node.scroll.offset[1] >= delta)
        );
    }
    assert!(ui.has_text("Fixture 0024"));
    assert!((1..=32).contains(&mounted_fixture_titles(&ui)));

    ui.dispatch_event(wheel(1_000_000.)).unwrap();
    assert!(ui.has_text("Fixture 4095"));
    assert!(!ui.has_text("Fixture 0000"));
    assert!((1..=32).contains(&mounted_fixture_titles(&ui)));
    assert!(
        ui.placed_nodes()
            .iter()
            .all(|node| node.paint.image.is_none())
    );

    // Return to the first queued covers so one completion is enough to see pixels.
    ui.dispatch_event(wheel(-1_000_000.)).unwrap();
    assert!(ui.has_text("Fixture 0000"));
    release_tx.send(()).unwrap();
    wake_rx.recv_timeout(timeout).unwrap();
    ui.update_view(Manager::poll_updates).unwrap();
    assert!(ui.placed_nodes().iter().any(|node| {
        node.paint
            .image
            .as_ref()
            .is_some_and(|image| image.size().contains(&512.))
    }));
}

#[test]
fn hovering_a_statistics_segment_reveals_the_matching_game_row() {
    const LAST_GAME: u32 = 255;
    let catalog = Catalog {
        games: (0..=LAST_GAME)
            .map(|id| {
                let mut daily_playtime = std::collections::BTreeMap::from([(
                    format!(
                        "2026-04-{:02}",
                        if id == LAST_GAME { 20 } else { id % 19 + 1 }
                    ),
                    if id == LAST_GAME { 1800 } else { 3600 },
                )]);
                if id == 0 {
                    daily_playtime.insert("2026-04-20".into(), 900);
                }
                Game {
                    id,
                    name: format!("Fixture {id:03}"),
                    daily_playtime,
                    ..Game::default()
                }
            })
            .collect(),
        ..Catalog::default()
    };
    let mut ui = Tester::new(Manager::new(catalog, None), 780, 750).unwrap();
    ui.click("统计").unwrap();
    ui.advance_frame(std::time::Duration::from_millis(300))
        .unwrap();
    assert!(
        ui.placed_nodes()
            .iter()
            .all(|node| node.scroll.offset[1] == 0.)
    );

    let mounted = mounted_fixture_titles(&ui);
    assert!((1..=12).contains(&mounted), "{mounted} mounted list rows");
    assert!(ui.find("Fixture 255").is_err());
    let segment = ui.find_at("Fixture 255 · 0h 30m", Some(0)).unwrap();
    let [x0, y0, x1, y1] = segment.bounds;
    ui.move_pointer(f64::from((x0 + x1) / 2.), f64::from((y0 + y1) / 2.))
        .unwrap();
    ui.advance_frame(std::time::Duration::from_millis(32))
        .unwrap();
    assert!(ui.has_text("总计"));
    assert!(
        ui.placed_nodes()
            .iter()
            .all(|node| node.scroll.offset[1] == 0.)
    );
    for _ in 0..20 {
        ui.advance_frame(std::time::Duration::from_millis(16))
            .unwrap();
    }
    assert!(ui.has_text("2026-04-20"));
    assert!(ui.has_text("总计"));
    assert!(ui.has_text("0h 45m"));
    assert!(ui.has_text("Fixture 000"));
    assert!(ui.has_text("0h 15m"));
    assert!(ui.has_text("0h 30m"));
    assert_eq!(
        ui.placed_nodes()
            .iter()
            .filter(|node| node.paint.backdrop_blur > 0.)
            .count(),
        1
    );

    // The whole date band should respond, including dates without a bar.
    ui.move_pointer(
        f64::from((x0 + x1) / 2. + x1 - x0 + 3.),
        f64::from((y0 + y1) / 2.),
    )
    .unwrap();
    assert!(ui.has_text("2026-04-21"));
    assert!(ui.has_text("0h 00m"));
    ui.move_pointer(20., 20.).unwrap();
    assert!(!ui.has_text("总计"));
    assert!(
        ui.placed_nodes()
            .iter()
            .all(|node| node.paint.backdrop_blur == 0.)
    );

    let mut scrolled = ui
        .placed_nodes()
        .iter()
        .filter(|node| node.scroll.offset[1] > 0.);
    let list = scrolled
        .next()
        .expect("hovering the chart should scroll the game list");
    assert!(
        scrolled.next().is_none(),
        "only the game list should scroll"
    );
    let mounted = mounted_fixture_titles(&ui);
    assert!((1..=12).contains(&mounted), "{mounted} mounted list rows");
    let target = ui.find("Fixture 255").unwrap();
    assert!(target.bounds[1] >= list.scroll.port[1]);
    assert!(
        target.bounds[3] <= list.scroll.port[3] + 1.,
        "target {:?}, viewport {:?}",
        target.bounds,
        list.scroll.port
    );
    let [x0, y0, x1, y1] = target.bounds;
    ui.move_pointer(f64::from((x0 + x1) / 2.), f64::from((y0 + y1) / 2.))
        .unwrap();
    ui.advance(std::time::Duration::from_millis(300)).unwrap();
    let another_segment = ui.find_at("Fixture 000 · 1h 00m", Some(0)).unwrap();
    let background = ui
        .placed_nodes()
        .iter()
        .find(|node| node.rect == another_segment.bounds)
        .unwrap();
    assert_eq!(
        background.world_opacity, 1.,
        "dimmed bars stay on the shared surface"
    );
}

#[test]
fn steam_picker_filters_a_virtualized_library() {
    let mut view = Manager::new(sample_catalog(), None);
    view.dialog = dialogs::Dialog::Steam {
        query: String::new(),
    };
    view.steam_games = Some(
        (0..2048)
            .map(|appid| galgame_core::steam::SteamGameEntry {
                appid,
                name: format!("Fixture {appid:04}"),
                install_dir: String::new(),
                size_on_disk: Some(2 * 1024 * 1024),
                cover_url: String::new(),
                exe_path: None,
            })
            .collect(),
    );
    view.modal.open();
    let mut ui = Tester::new(view, 780, 750).unwrap();
    assert!(ui.has_text("Fixture 0000"));
    assert!(!ui.has_text("Fixture 2047"));
    assert!((1..=16).contains(&mounted_fixture_titles(&ui)));

    ui.advance_frame(std::time::Duration::from_millis(250))
        .unwrap();
    ui.click("搜索 Steam 游戏").unwrap();
    ui.type_text("Fixture 2047").unwrap();
    assert!(ui.has_text("Fixture 2047"));
    assert!(!ui.has_text("Fixture 0000"));
}

#[test]
fn archive_list_mounts_visible_backups_and_exposes_each_copy() {
    use galgame_core::archive::ArchiveInfo;

    let catalog = sample_catalog();
    let id = catalog.games[0].id;
    let mut view = Manager::new(catalog, None);
    view.dialog = dialogs::Dialog::Saves(id);
    view.archives = Some((
        id,
        (0..1024)
            .map(|index| ArchiveInfo {
                name: format!("Fixture {index:04}.squashfs"),
                size: 1024,
            })
            .collect(),
        vec![ArchiveInfo {
            name: "Fixture 1023.squashfs".into(),
            size: 1024,
        }],
    ));
    view.modal.open();

    let ui = Tester::new(view, 780, 750).unwrap();
    assert!(ui.has_text("Fixture 1023.squashfs"));
    assert!(!ui.has_text("Fixture 0000.squashfs"));
    assert!((1..=16).contains(&mounted_fixture_titles(&ui)));
    assert!(ui.has_text("删除本地备份"));
    assert!(ui.has_text("删除远端备份"));
}

#[test]
fn native_forms_show_and_edit_existing_settings() {
    use galgame_core::{db::Config, plugin::PluginInstance};

    let profile = tempfile::tempdir().unwrap();
    let mut seed = Config::default();
    seed.plugin_metadatas.execute.config_defaults.cmd = "existing-command".into();
    let day = chrono::NaiveDate::from_ymd_opt(2026, 4, 18).unwrap();
    seed.games.push(galgame_core::db::Game {
        id: 1,
        name: "Fixture game".into(),
        use_time: chrono::TimeDelta::seconds(120),
        daily_playtime: [(day.to_string(), 120)].into(),
        ..Default::default()
    });
    let backend = Backend::start(profile.path().to_owned(), None, Some(seed)).unwrap();
    let mut view = Manager::new(backend.catalog().unwrap(), None);
    view.connect(backend);
    let mut ui = Tester::new(view, 780, 750).unwrap();
    ui.click("插件").unwrap();
    ui.click("执行外部命令").unwrap();
    ui.advance_frame(std::time::Duration::from_millis(250))
        .unwrap();
    assert!(ui.has_text("执行时机"));
    assert!(ui.has_text("existing-command"));
    ui.click("执行时机").unwrap();
    ui.advance_frame(std::time::Duration::from_millis(250))
        .unwrap();
    ui.click("游戏退出后").unwrap();
    ui.advance_frame(std::time::Duration::from_millis(250))
        .unwrap();
    ui.click("保存默认配置").unwrap();
    assert!(matches!(
        super::plugin_editor::PluginKind::Execute.default_instance(&galgame_core::db::CONFIG.lock().plugin_metadatas),
        PluginInstance::Execute { config } if config.on == galgame_core::plugin::config::ExecutePhase::GameExit
    ));

    ui.click("设置").unwrap();
    ui.click("设备").unwrap();
    ui.advance_frame(std::time::Duration::from_millis(250))
        .unwrap();
    assert!(ui.has_text("UUID"));
    ui.click("添加变量").unwrap();
    assert!(ui.has_text("保存设备"));
    ui.click("变量名").unwrap();
    ui.type_text("games").unwrap();
    ui.click("变量值").unwrap();
    ui.type_text("/example/games").unwrap();
    ui.click("保存设备").unwrap();
    assert_eq!(
        galgame_core::db::CONFIG
            .lock()
            .get_device()
            .unwrap()
            .variables["games"],
        "/example/games"
    );

    ui.click("统计").unwrap();
    ui.advance_frame(std::time::Duration::from_millis(250))
        .unwrap();
    ui.click("编辑每日时长").unwrap();
    ui.advance_frame(std::time::Duration::from_millis(250))
        .unwrap();
    assert!(ui.has_text("2026-04-18"));
    ui.click("移除日期").unwrap();
    ui.click("保存").unwrap();
    {
        let config = galgame_core::db::CONFIG.lock();
        assert!(config.games[0].daily_playtime.is_empty());
        assert_eq!(config.games[0].use_time, chrono::TimeDelta::zero());
    }
    ui.advance_frame(std::time::Duration::from_millis(250))
        .unwrap();
    ui.update_view(|view| view.open_editor(Some(1))).unwrap();
    ui.advance_frame(std::time::Duration::from_millis(250))
        .unwrap();
    assert!(ui.has_text("添加时间"));
    assert!(ui.has_text("最后游玩时间"));
    ui.click("添加插件").unwrap();
    ui.advance_frame(std::time::Duration::from_millis(250))
        .unwrap();
    ui.click("执行外部命令").unwrap();
    ui.advance_frame(std::time::Duration::from_millis(250))
        .unwrap();
    ui.click("保存更改").unwrap();
    let config = galgame_core::db::CONFIG.lock();
    assert!(matches!(
        config.games[0].plugins.as_slice(),
        [PluginInstance::Execute { config }] if config.cmd == "existing-command"
    ));
}

mod scroll_profile;
