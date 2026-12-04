# GalgameManager · Plico

原生桌面前端，与 Tauri 客户端共享游戏、插件、存档和同步的 Rust 服务。

## 运行

```sh
cargo run --locked --manifest-path src-plico/Cargo.toml -- --demo
cargo run --locked --manifest-path src-plico/Cargo.toml -- --config /path/to/config.toml
```

`--demo` 会创建一次性游戏库。八个虚构游戏有独立封面、游玩历史和存档。点击封面会运行一个约三秒的测试程序，测试程序更新自己的存档，退出后用正常流程写入游玩时长。第一款游戏还会触发执行命令插件。存档同步指向同一临时目录里的本地存储。

正常模式下，Plico 默认把库、日志和缓存写到 `~/.config/GalgameManager-plico`。可以用 `--profile DIR` 分开多个库。新库可通过 `--config FILE` 导入现有 TOML。如果没有传入文件，首次启动会尝试复制原版配置。此后两个前端各自管理配置，导入的安装、存档和存储路径仍指向配置里的位置。

Plico 可编辑游戏库，启动游戏并计时，管理本地和远端存档，设置存储和设备变量，以及使用 Windows Steam 导入。全局插件开关在插件页，单游戏插件参数目前用 JSON 编辑。上传、拉取配置可在设置中手动发起。

## 验证

```sh
cargo test --locked --manifest-path src-plico/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml --no-default-features --test native_backend
```

后端用例只使用临时目录、短时测试进程和本地存储，覆盖插件 hook、计时、备份、上传、删除本地副本、下载、恢复、封面缓存和配置写回。
