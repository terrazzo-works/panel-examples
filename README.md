# panel-examples

用 [`panel-sdk`](https://github.com/terrazzo-works/panel-sdk-rust) 编写的示例插件。

| 插件 | 说明 | 需要配置 |
| --- | --- | --- |
| `github-status` | 拉 GitHub 状态摘要，用 `row`/`column`/`grid` 拼一个仪表盘：总状态徽章 + 组件网格 + 事件列表 | 无（公共 API；可选 `base_url`、`max_components`） |
| `gotify-inbox` | 轮询 Gotify `GET /message`，展示未读消息 | `base_url`、`max_messages`、凭据 `gotify.token` |

## 构建

```bash
./scripts/build-plugin.sh gotify-inbox   # 产出 gotify-inbox/plugin.wasm
```

构建目标刻意使用 `wasm32-unknown-unknown` 而不是 `wasm32-wasip1`：

- `wasip1` 会链接 `wasi_snapshot_preview1`，组件因此 import `wasi:cli/*`、`wasi:filesystem/*`；
- 那是宿主**故意不提供**的能力，实例化会直接失败；
- 插件只允许 import `terrazzo-works:plugin/{types,host}`，脚本最后会把 import 列表打印出来自查。

## 安装到宿主

```bash
# 宿主默认读 $XDG_DATA_HOME/terrazzo/plugins，也可用 TERRAZZO_PLUGIN_DIR 覆盖
mkdir -p ~/.local/share/terrazzo/plugins/gotify-inbox
cp gotify-inbox/plugin.json gotify-inbox/plugin.wasm ~/.local/share/terrazzo/plugins/gotify-inbox/
cargo run --manifest-path ../panel-host/Cargo.toml
```

## 作为插件源订阅

`index.yaml` 是一份**插件源索引**，宿主的「源」tab 订阅它之后就能像软件源一样浏览、
安装这里的所有插件，不用手工拷文件：

```
https://raw.githubusercontent.com/terrazzo-works/panel-examples/main/index.yaml
```

索引由脚本生成，别手改：

```bash
./scripts/index.sh v0.0.1-preview.2     # 需要 gh/curl 能访问该 tag 的 Release 资产
git add index.yaml && git commit -m "chore(source): refresh index for <tag>"
```

它把每个 `plugin.json` 里的 `id` / `name` / `version` / `api_version` /
`description` 和该 tag 的 Release 资产地址、`.sha256` 拼在一起，所以索引与清单不会
漂移。宿主的格式约定见 `panel-host/README.md` 的「插件源」一节：`schema` + `plugins[]`，
每条必须有 `id` 与 `download`，`sha256` 可选（有就先校验再安装）。

## github-status：2.0 契约的布局示例

不带凭据，装完就能跑（拉 `https://www.githubstatus.com/api/v2/summary.json`）。
它想说明的是「插件只声明结构」这件事：

```
column                                   ← 根节点
├── row[ badge(总状态), text(组件数) ]
├── divider
├── grid(columns=2)                      ← 网格里每一格又是一个 row
│   ├── row[ text(组件名), badge(状态) ]
│   └── …
├── divider                             ← 有 incident 时才出现
├── list(事件标题)
└── text(source: www.githubstatus.com)
```

- 节点是**扁平 arena + 索引**：`ui.root` 指向根，容器的 `children` 是索引，所以
  `grid → row → text/badge` 这种三层嵌套不需要递归类型。
- 颜色、圆角、间距全由宿主决定；插件里没有任何 `Color`。
- 每条失败路径都降级成一个 error 徽章（JSON 坏了、主机不在白名单、超时……），
  不会 trap 掉整个面板。

`base_url` 同时用于 HTTP 白名单：宿主只允许 GET 这台的 host。

## 配置 gotify-inbox

面板里点 ⚙：

| 字段 | 写入位置 | 说明 |
| --- | --- | --- |
| `Gotify Base URL` | `~/.config/terrazzo/plugins/works.terrazzo.gotify-inbox.json`（0600） | 同时作为 HTTP allowlist 的主机 |
| `Max messages` | 同上 | 1–20，默认 5 |
| `Gotify Application Token` | **OS keychain**（`secret-tool` / `security`） | 绝不落盘、绝不进 `plugin.json` |

Token 的获取路径：`panel_sdk::host_functions::credential("gotify.token")` → 宿主 `get-credential`
→ keychain。示例代码里没有任何硬编码凭据。
