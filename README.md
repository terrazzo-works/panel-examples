# panel-examples

用 [`panel-sdk`](https://github.com/terrazzo-works/panel-sdk-rust) 编写的示例插件。

| 插件 | 说明 | 需要配置 |
| --- | --- | --- |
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

## 配置 gotify-inbox

面板里点 ⚙：

| 字段 | 写入位置 | 说明 |
| --- | --- | --- |
| `Gotify Base URL` | `~/.config/terrazzo/plugins/works.terrazzo.gotify-inbox.json`（0600） | 同时作为 HTTP allowlist 的主机 |
| `Max messages` | 同上 | 1–20，默认 5 |
| `Gotify Application Token` | **OS keychain**（`secret-tool` / `security`） | 绝不落盘、绝不进 `plugin.json` |

Token 的获取路径：`panel_sdk::host_functions::credential("gotify.token")` → 宿主 `get-credential`
→ keychain。示例代码里没有任何硬编码凭据。
