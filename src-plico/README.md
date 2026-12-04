# GalgameManager · Plico

原版桌面布局的 Plico 预览。用本地示例查看各页面，或只读打开已有的 GalgameManager 配置。

```sh
cargo run --locked --manifest-path src-plico/Cargo.toml -- --demo
cargo run --locked --manifest-path src-plico/Cargo.toml -- --config /path/to/config.toml
```

未传入路径时会尝试读取 `~/.config/GalgameManager/config.toml`。封面来自配置指向的本地文件或 GalgameManager 的现有图片缓存。

可切换游戏、插件、统计和设置页面，按名称、最近游玩和时长排序，打开编辑及存档管理弹窗，切换深浅色和中英文。游戏编辑和插件开关仅在本次预览中生效。游戏启动、存档操作、云同步和插件执行尚未接入。

```sh
cargo test --locked --manifest-path src-plico/Cargo.toml
```
