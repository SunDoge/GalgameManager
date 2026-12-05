use super::*;
use plico_desktop::testing::Tester;

#[test]
fn original_routes_and_edit_dialog_settle() {
    let mut catalog = sample_catalog();
    catalog.games.truncate(5);
    let mut ui = Tester::new(Manager::new(catalog, None), 1040, 750).unwrap();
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
    assert_eq!(
        config.cover_paths(Path::new("/fixture")),
        [(13, vec![Path::new("/fixture/cover.png").to_owned()])]
    );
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
    wake_rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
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
