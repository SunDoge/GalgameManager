use super::*;
use plico_desktop::testing::Tester;

#[test]
fn original_routes_and_edit_dialog_settle() {
    let mut catalog = sample_catalog();
    catalog.games.truncate(5);
    let mut ui = Tester::new(Manager::new(catalog, None), 1040, 750).unwrap();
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
