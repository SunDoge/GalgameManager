# GalgameManager · Plico

原生桌面前端，与 Tauri 客户端共享游戏、插件、存档和同步的 Rust 服务。

## 启动

使用 Rust 和 Cargo，在仓库根目录运行以下任一命令。

```sh
# 演示模式，使用含 2,048 款游戏的临时库
cargo run --release --locked --manifest-path src-plico/Cargo.toml -- --demo

# 用更大的游戏库测试首页封面滚动
cargo run --release --locked --manifest-path src-plico/Cargo.toml -- --demo-games 4096

# 正常启动
cargo run --locked --manifest-path src-plico/Cargo.toml

# 导入已有配置到一个新的独立游戏库
cargo run --locked --manifest-path src-plico/Cargo.toml -- --profile ./my-library --config /path/to/config.toml
```

`--demo` 会创建一次性游戏库。首页默认有 2,048 款虚构游戏，窗口标题会显示数量。前八款保留原演示内容，其余条目使用构建时生成的 1536×2048 封面模板，游玩记录分布在约四年的窗口内。Demo 启动时只写出模板文件，各游戏仍有独立的缩略图缓存键。每次重新启动 Demo 都会创建新的临时库，可用来观察首页首次滚动时的封面加载。`--demo-games 8` 可打开原来的小库。点击封面会运行一个约三秒的测试程序，测试程序更新自己的存档，退出后用正常流程写入游玩时长。第一款游戏还会触发执行命令插件。存档同步指向同一临时目录里的本地存储。

正常模式下，Plico 默认把库、日志和缓存写到 `~/.config/GalgameManager-plico`。可以用 `--profile DIR` 分开多个库。新库可通过 `--config FILE` 导入现有 TOML。如果没有传入文件，首次启动会尝试复制原版配置。此后两个前端各自管理配置，导入的安装、存档和存储路径仍指向配置里的位置。

Plico 可编辑游戏库，启动游戏并计时，管理本地和远端存档，设置存储和设备变量，以及使用 Windows Steam 导入。插件页可通过表单调整全局开关和新游戏的默认参数，游戏编辑器可配置单个游戏的插件、查询 VNDB 封面和修改累计时长。统计页支持批量编辑每日记录。

配置了存储后，正常模式启动时会安全拉取配置，并按设置间隔安全上传。间隔为 0 可关闭自动上传。手动同步默认检查冲突，需要覆盖时再使用设置里的强制操作并确认。Demo 使用临时存储，只响应用户手动发起的配置同步。

## 验证

```sh
cargo test --locked --manifest-path src-plico/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml --no-default-features --test native_backend
```

后端用例只使用临时目录、短时测试进程和本地存储，覆盖插件 hook、计时、备份、上传、删除本地副本、下载、恢复、封面缓存、配置写回和每日时长编辑。它也验证了切换压缩格式后，旧备份仍可恢复。

### 原生窗口截图与帧间隔

在已解锁的 Linux x86-64 X11 会话中运行。需要 Node.js 26.1+、`xdotool`、ImageMagick 和 `libXpresent.so.1`。

```sh
cargo build --locked --release --manifest-path src-plico/Cargo.toml
node src-plico/tests/desktop-perf.ts screenshots src-plico/target/release/galgamemanager-plico ./artifacts/plico
node src-plico/tests/desktop-perf.ts measure src-plico/target/release/galgamemanager-plico ./artifacts/plico 3
```

截图使用演示库，包含统计图的悬浮信息。帧间隔测试创建有 512 款游戏和 128 条设备路径变量的临时配置，持续滚动首页、统计排行以及设置的通用和设备页，以 X11 Present 完成事件的时间戳统计帧间隔。设置页如果低于指定刷新率的 85%，或 P95 帧间隔超过两个刷新周期，命令会退出失败。输出目录内包含截图、显卡日志、逐帧数据和统计结果。在对应刷新率的显示会话中传入目标值，例如 `3 120` 表示以约 120 次滚轮输入每秒运行三轮。

## 滚动性能复测

以下 Release 测试使用 512 项游戏库和 8 张已解码的封面，通过滚轮事件驱动实际游戏库页面，并读取离屏 GPU 时间。Intel ARL 核显在 960×740 下的 GPU 中位耗时从约 6.3 ms 降到 2.8 ms。测试计时不包含窗口合成或显示器呈现。

```sh
PLICO_GPU_TIMER=1 cargo test --locked --manifest-path src-plico/Cargo.toml --release profile_library_scroll -- --ignored --nocapture
```
