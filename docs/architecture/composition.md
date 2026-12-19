# 界面组合与插件运行时

适用范围为 Windows 版 2.1.0 和插件 API 2。播放器自带曲库、播放页、设置和基础操作。主题、目录挂载和按钮可以完全由清单描述，交互脚本只在收到订阅事件或用户操作后运行。

## 四个插件同时启用

“收藏优先”改变侧栏顺序，“夜色”改变配色，“快捷播放”在主页追加控件，“只读目录”提供音乐来源。四个包均只有 `plugin.json`，可以停用 JavaScript 引擎。另一个互动包可以在同一页提供自己的表单。

| 需求 | 清单 | 宿主行为 |
| --- | --- | --- |
| 追加控件 | `layout.append`、`before`、`after` | 在当前页排序。相邻插件不存在时保持默认顺序，出现环时只忽略闭环的边 |
| 修改外观 | `appearance` | 颜色、字体、间距和动效逐项合并。不同属性可以来自不同插件 |
| 独占区域 | 侧栏导航、页面主布局、播放栏、歌词、封面 | 在“设置 → 插件 → 界面优先项”按区域选择。选择存入 `ui-owners.json`，以插件 ID 为准 |
| 多入口动作 | `commands` 和 `command:名称` | 按钮、菜单、快捷键调用同一条命令。宿主验证来源、动作和当前条件 |
| 歌曲信息列 | `columns` | 以格式、序号、播放次数、歌词和喜欢状态为字段。同名列由用户选择来源，窄窗口按可用宽度收起 |
| 双击歌曲 | `double-click` | 安装时保持单击播放。用户可选单击聚焦、双击执行命令，或随时恢复默认 |
| 纯声明 | `declarative: true` | 包内无脚本、钩子或联网域名。界面使用 Slint 原生组件 |
| 目录分页 | `input.replyBytes` | 目录最多 64 行，按引擎协商 8 KiB 或 64 KiB。UI 消息仍限 8 KiB |

### 从清单到画面

```mermaid
flowchart LR
    A[清单与已安装文件] --> B[版本和依赖解析]
    B --> C[有效插件快照]
    C --> D[界面优先项]
    C --> E[命令和快捷键]
    C --> F[事件订阅]
    D --> G[当前页原生组件]
    E --> G
    F --> H[按需脚本会话]
    H -->|校验代次与请求编号| G
```

[组合规则](../../src/hooks/compose.rs)只在插件结构或用户选择变化时重建。[页面挂载](../../src/hooks/pages.rs)保留未变区块的组件状态、输入和请求编号。主布局确定内置区域的排列，追加块仍能展示。每包每块上限为 48 个组件，每页最多 160 行、384 个组件。可滚动页面在视口上、下各多准备一行。文字输入框保留编辑状态。超过预算时保留已排入的完整区块。

[动作分发](../../src/actions.rs)把扩展命令展开成 `cmd:插件ID.命令ID`。菜单建立和点击执行时各判断一次 `when`。快捷键优先保留内置绑定和用户的明确设置，插件默认值遇到占用会提示。插件只能打开自己的面板或请求宿主列出的动作。喜欢当前歌曲遵循播放来源，右击另一首时曲目面板使用右击目标。选择的歌曲元数据一直保留到面板关闭，脚本交互和通知刷新复用同一份快照。队列和歌词行提供独立的命令菜单。右击歌词时由原有绘制线程根据当前歌词位置命中行，返回前再检查播放页和歌曲代次。

## 依赖、冲突与恢复

| 情况 | 处理 |
| --- | --- |
| 要求某项能力 | `requires` 接受满足版本范围的有效提供者。市场列出候选，用户自行选择安装和授权 |
| 只接受特定插件 | `depends` 以包 ID 和语义版本范围声明。缺失、停用、版本不符和循环会给出不同原因 |
| 某版本不能共存 | `conflicts` 由任一方声明即生效。主动启用时拦截后一个，绕过安装器复制到目录的冲突包均暂停，等待用户选择 |
| 更新影响其他包 | 先在内存中替换候选并重新计算。[预检查](../../engine/src/graph.rs)不通过时保留原包 |
| 依赖被停用或移除 | 暂停受影响的整条链，保留用户启用意愿。依赖恢复后自动重算，未受影响的插件保持运行 |
| 只争用同一区域 | 用户决定该处由谁提供，其他区域仍按各自的选择显示 |

### 示例

插件甲需要共用库 1.x，市场同时有 1.11 和 2.0。列表只显示共用库一次，从甲的依赖入口打开的详情会指向 1.11 的固定提交。同一版本有多个修订时只允许最新修订。如果本机已经在用 2.0，市场保留当前版本并给出冲突原因。

[安装建议](../../src/extensions/resolve.rs)只在查看市场时由后台线程计算。先按包 ID 和能力建立索引，保留版本排序。命名依赖只查看对应 ID，能力依赖会同时考虑实现同一协议的不同插件。再用当前启用集合和候选包模拟依赖关系，遇到分支版本不兼容时回溯。每次只引导用户处理一个当前能安装的前置包，操作结束后重新计算。一个配置内每个包 ID 最多选择一个版本，探索限制为 32 个候选层级和总计 10 万步。执行安装前按实际磁盘状态复查，目录和权限始终由清单 ID 决定。

安装与启用分开处理。文件安装默认停用。市场“获取”只操作当前确认的包。更新已停用包后维持停用状态。先点“查看依赖”或“选择依赖”检查需要的功能，返回原插件后再决定是否获取。联网始终需要用户单独授权。

## 启动和热重载

1. [插件清单](../../engine/src/plugins.rs)提供只读快照，加载阶段不执行插件代码。界面无需每帧扫描清单。脚本可订阅 `app.ready`，收到该事件会触发首次执行。
2. [目录监听](../../src/extensions.rs)延后启动，合并连续变化路径。只复查发生变化的包和之前报错的条目。路径未知或监听器要求重新扫描时执行全量检查。旧快照不能覆盖更新的安装。
3. [任务队列](../../src/hooks/jobs.rs)分离交互和通知，分别限制为 24 和 64 个待处理任务。同一来源的重复通知合并，队列满时向前台反馈。空闲两秒后退出调度线程。
4. [脚本运行时](../../engine/src/runtime.rs)按引擎、插件版本和账号会话隔离，同时保留最多两个工作进程。单进程最多处理 256 次请求，空闲五秒退出。每次请求新建 Boa 上下文。声明 `session_protocol: 1` 的引擎支持这种复用，旧引擎仍按次调用。
5. 替换包、撤销授权或退出账号时回收相应会话。旧代次或已经离开的页面不能接收迟到回复。点击等待期间禁止用旧状态刷新同一面板。
6. 点开插件名可查看依赖、调用耗时、排队和工作进程计数。[诊断](../../engine/src/runtime_metrics.rs)只在内存中保留至多 256 个插件的统计，不记录请求正文、路径、歌曲和凭据。

## 界面与动效

内容区域保留平整底色。侧栏和播放条浮在内容上，菜单、插件面板和控件共享明暗配色及边缘高光。封面方形区域和标题底色分别计算，取色使用已解码的封面。横向缩放时，列间距随窗口宽度连续变化，新增列进入时只移动受影响的行。整页无需重复播放入场动画。参考 [Apple 材质设计](https://developer.apple.com/design/human-interface-guidelines/materials) 和 [Mac 版 Music 的实际布局](https://cdn.macstories.net/cleanshot-2025-09-03-at-13-55-58-2x-1756922225748.png)。

## 使用示例

在「设置 → 插件 → 从文件安装」选择插件包，再打开对应开关。首次联网安装的基础合集仍为本地歌词、双语译文和 JavaScript 引擎。以下扩展均可单独移除。

| 可选插件 | 可以在哪里试用 |
| --- | --- |
| 夜色 | 查看资料库、菜单、队列和设置的深色外观 |
| 收藏优先 | 查看侧栏常用分组的位置。与另一套导航规则同时启用时，可以在界面优先项中切换 |
| 快捷播放 | 主页出现三个按钮，在队列菜单和快捷键设置里也能找到同一组操作 |
| 只读目录 | 在音乐来源中挂载一个现有目录。只对已授权的目录生效 |
| 曲目信息 | 来自 SDK。安装 JS 引擎之后试用，查看歌曲的格式和播放次数。在原生歌词行上右击可查看对应时间区间 |

## 复测

测试工具运行在独立的 Windows 桌面和临时曲库。先准备四个相邻仓库、已签名的 Essentials、ANGLE、演示曲库和独立的版本基线。把普通 release 和带 `view-tests` 的可执行文件分别保存。测试模式的 GPU 回读、脚本交互和普通模式的启动时间单独记录。

命令中的 `$stage`、`$baseStage` 分别为开发版和 2.0.9 的程序目录，含测试用签名基础包。准备方式见[测试曲库与播放测量](../../tools/showcase/README.md)。`$declarative` 是四个纯声明扩展包所在的文件夹。若官方插件单独建了开发工作树，可为 `check_catalog.py` 和 `check_composition.py` 追加 `--official <工作树路径>`。

```powershell
cargo test --workspace --release --locked
cargo clippy --release --features view-tests --all-targets --workspace --locked
cargo build -p sideb-engine --examples --release --locked
python tools/check_catalog.py target/release/examples/check_catalog.exe
python tools/check_composition.py target/release/examples/measure_sessions.exe --only sessions --stage $stage --previous-stage $baseStage
python tools/isolated.py tools/check_composition.py $views
python tools/isolated.py tools/check_composition.py $views --only controls
python tools/isolated.py tools/check_composition.py $views --only storefront --stage $stage
python tools/isolated.py tools/check_composition.py $views --only appearance --stage $stage
python tools/isolated.py tools/check_composition.py $views --only visible --stage $stage
python tools/isolated.py tools/check_composition.py $views --only targets --stage $stage
python tools/isolated.py tools/check_composition.py $views --only resize --width 1230 --height 876
python tools/check_shelf.py $resizeFolder
python tools/isolated.py tools/bench_composition.py $baseline $candidate --runs 20
python tools/isolated.py tools/bench_composition.py $baseViews $views --first-frame --runs 20
python tools/showcase/native_launch.py $baseStage $stage $launchResults --runs 20
python tools/showcase/reload.py $stage "$declarative/night-mode.sbp" "$stage/reload.json"
python tools/showcase/qhd.py $stage $output --check-private
python tools/showcase/qhd.py $baseStage $reference --check-private --layout 2.0.9
python tools/isolated.py tools/showcase/cadence.py $baseViews $views --stage $stage --output $timing --extras $declarative --runs 2
```

正式发布需先固定 SDK 提交，再构建并签名官方插件，最后按仓库和提交号更新市场。开发例子、测试目录与本地编译的引擎不得写入线上索引。可选主题和按钮不改变首次启动的基础插件集合。

## 本机实测

2026 年 12 月 19 日，Windows x64，2560 × 1440，Skia OpenGL，上限 120 FPS。对照使用 2.0.9 的 63e764c，开发版和对照使用相同的 1 万首演示曲目与相同的插件文件。每批每版预热一次后，交替交换启动顺序。

| 配置 | 事件循环（每版轮数） | 事件循环中位变化 | 首帧回读中位变化 | 事件循环后 USS 变化 | 首帧回读后 USS 变化 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 未安装插件 | 20 | -0.70% | +1.50% | -0.34 MiB | +1.36 MiB |
| 三个基础插件 | 60 | +4.33% | -0.21% | +1.45 MiB | -0.54 MiB |
| 基础插件和 50 个非当前页扩展 | 20 | +2.80% | +0.90% | -1.08 MiB | -0.91 MiB |

首帧单独使用测试构建，取每版 20 轮完成首张画面 GPU 回读的时间。普通构建记录窗口进入事件循环的时间。两组的独占驻留内存（USS）都取标记后 1.05 秒。基础插件的事件循环首批开发版慢 6.31%，表中包含首批 20 轮和复测 40 轮。开发版额外挂载 50 个声明式主页扩展（共 150 个组件）时，首帧回读 20 轮的中位时间为 1075.4 ms，独占内存中位数为 48.81 MiB。上述启动采样均未发现脚本子进程。

基础插件的事件循环计时超过 3% 复测线。另一组改为普通启动，将两版程序都命名为 SideB.exe，保留托盘和目录监听，使用 12 首演示曲和三个基础插件。首批每版 20 轮，首次消息响应中位数由 941.89 ms 变为 991.08 ms。按同样条件复测每版 40 轮，两批合并后每版 60 轮如下。

| 从启动到 | 2.0.9 | 开发版 | 变化 |
| --- | ---: | ---: | ---: |
| 默认窗口首次消息响应 | 908.02 ms | 923.96 ms | +1.75% |
| 调整到 2K 后再次响应 | 967.34 ms | 988.50 ms | +2.19% |
| 调整后 1.5 秒的专用工作集 | 41.29 MiB | 41.02 MiB | -0.27 MiB |

另用相同计时点的两个独立构建分解耗时，每版每组交替 10 轮。普通窗口中，基础清单读取中位数从 1.95 ms 到 2.42 ms，和设备初始化并行。首帧绘制到换帧从 109.39 ms 到 134.25 ms，其中组件绘制从 49.08 ms 到 52.98 ms，Skia 提交从 51.41 ms 到 69.26 ms。两版预热后的 ANGLE 程序缓存均命中，普通窗口分别使用 21 和 24 个程序。一万首 2K 演示数据下，首帧绘制到换帧分别为 167.13 ms 和 161.81 ms。此组用于定位耗时，未计入普通版统计。

连续播放测试使用 12 首离线演示曲目。普通和加装四个界面扩展的配置各测两轮，每轮播放 60 秒。进程树专用工作集末 30 秒各轮中位值为 54.26 至 56.44 MiB，返回首页时短时峰值最高 72.18 MiB。播放段总工作集中位值为 126.55 至 129.94 MiB，包含共享页。

开发版四轮末段平均为 119.83 至 119.97 FPS。额外连续三次切换播放页，在普通和加装四个界面扩展的两组中，六段末尾分别为 119.9、119.9、120.0 和 119.8、119.7、120.0 FPS，返回峰值最高 73.38 MiB。以上均在允许 1 帧浮动的范围内。检查工具默认仍要求末段平均达到 120 FPS，可通过 `--fps-tolerance 1` 复现允许的误差。2.0.9 两轮为 119.83、120.00 FPS。另用测试构建记录实际重绘间隔，开发版各轮 P95 为 9.36 至 9.59 ms，最长 18.16 ms。测量范围止于 UI 线程的重绘回调，未采集物理显示器扫描输出。

新版 JavaScript 引擎做了五轮共 1,340 次脚本请求测试。每轮 255 次热调用的 P95 最高为 2.474 ms。进程复用需要声明 `session_protocol: 1` 的新版引擎。JavaScript 2.1.0 引擎已支持该协议，2.0.0 引擎仍走单次请求。
