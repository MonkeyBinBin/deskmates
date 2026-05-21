# Deskmates

桌面常駐視窗,把 Claude Code 與 Codex CLI 的 session 狀態畫成一間辦公室。
每個活躍 session = 一個工位的員工,狀態驅動動畫。

![Deskmates 截圖](docs/images/screenshot.png)

## 架構

```
~/.claude/projects/**/*.jsonl  ─┐
~/.codex/sessions/**/*.jsonl   ─┤→ scanner.rs ─→ SessionView[] ─→ React office
                                │   (parser.rs 解析 JSONL)
              FSEvents + 5s 輪詢 ┘   (model.rs 狀態機)
```

- **Rust 端**:`FSEvents` 監看兩個 session 根目錄,debounce 後 emit `sessions-updated`;另有 5s 輪詢備援(cloud-synced 目錄 FSEvents 可能漏事件)。
- **前端**:React 監聽 event,渲染 `Desk[]`。`status` 對應員工動作。

## 狀態機(model.rs `infer_status` + scanner.rs Codex 分支)

Claude Code(`infer_status`):

| status | 判定 | 辦公室 |
|---|---|---|
| running | proc 在 + 最後對話行是 user message | 員工打字(指令已下、回應未出) |
| waiting | proc 在 + 最後對話行是 assistant / turn 之間 | 員工舉手、冒「?」 |
| idle | proc 在但 >10min(`IDLE_AFTER_SEC`)無對話 | 員工發呆 |
| offline | proc 不在(`pgrep -x`) | 不渲染工位,計入 "off" 數字 |

Codex(`scanner.rs::codex_task_state`,因為 Codex 會 stream 中間的 assistant message,last-role 不可靠):

| status | 判定 |
|---|---|
| running | proc 在 + 最近一筆 task event 是 `task_started`(且 ≤10min,否則視為 crash 退回 `infer_status`) |
| 其他 | 退回 `infer_status`(同 Claude Code 表) |

超過 `ACTIVE_AFTER_SEC`(30min)無對話的 session 直接不入列 desk。

**為什麼 running 靠 proc + role 而非檔案新鮮度**:CLI agent 的 assistant turn 是跑完才寫進 JSONL,跑的過程中檔案靜止。光看 mtime 抓不到「正在跑」。可靠信號是 process 活著且最後一句是 user(指令已收、回應未出)。Codex 因為 stream 中間訊息,改吃 `task_started`/`task_complete` 事件。

`age` 以最後一筆**對話行的 `timestamp`** 為準,不是檔案 mtime —— Claude Code 會在 session 結束後才補寫 `file-history-snapshot`,mtime 會被污染。

## Schema(已驗證 2026-05-18)

| | 對話行 | token 來源 |
|---|---|---|
| Claude Code | `type:"user"\|"assistant"`,role 在 `message.role` | assistant 行的 `message.usage` |
| Codex | `type:"response_item"` + `payload.type:"message"`,role 在 `payload.role` | `type:"event_msg"` + `payload.type:"token_count"` 的 `payload.info.total_token_usage`(累計值) |

非對話行(`file-history-snapshot`、`ai-title`、Codex 的 reasoning `response_item` 等)在 `parser.rs` 歸為 `Meta`,scanner 往回掃時跳過。

## 跑起來

```bash
npm install && npm run tauri dev
```

需求:Node、Rust toolchain、Tauri 2 前置(Xcode CLT)。

## 打包與分發(macOS)

```bash
npm run tauri build
```

產出路徑:

```
src-tauri/target/release/bundle/
├── macos/Deskmates.app                       # app bundle 本體
└── dmg/Deskmates_0.1.0_aarch64.dmg           # 分發給別人就這一個
```

分發只要 `.dmg` 一個檔案,內含完整 `.app`。使用者雙擊 → 拖到 Applications → 開啟。

### 注意事項

1. **未簽名 → Gatekeeper 會擋**
   未簽名 / 未公證的 app 在別人電腦會出現「無法打開,因為無法驗證開發者」或「已損毀」。對方需:
   - 右鍵 → 打開(第一次),或
   - 系統設定 → 隱私權與安全性 → 仍要打開
   寄檔案給對方時要附上這段說明。

2. **CPU 架構**
   - Apple Silicon build 預設只有 `aarch64`,Intel Mac 不能用
   - 要支援兩種架構,build 通用二進位:
     ```bash
     npm run tauri build -- --target universal-apple-darwin
     ```
     產出檔名變成 `Deskmates_0.1.0_universal.dmg`

3. **正式發佈(之後再做)**
   需 Apple Developer 帳號(USD 99/年)+ Developer ID 簽名 + Apple Notarization + Stapling。
   設定在 `tauri.conf.json` 的 `bundle.macOS.signingIdentity` + 環境變數
   `APPLE_ID` / `APPLE_PASSWORD` / `APPLE_TEAM_ID`。
   做完對方下載打開不會有任何警告。

## ⚠️ 待校正 / 已知限制

1. **`main.rs` 的 `set_pinned`**
   `set_always_on_top` + `set_visible_on_all_workspaces` 只做到「釘最前面、跨 workspace」。「沉到桌面圖示層」Tauri 標準 API 不給,需另寫 native window level(NSWindow.level)。標 TODO,實作前先確認 Tauri 2 是否有對應 plugin。

2. **Claude Code `running` 偵測仍有盲點**
   只在「proc 在 + 最後一行是 user」時成立。若 agent 自己連續跑多輪 tool call(中間沒有 user 行),期間最後一行可能是 assistant,會被判成 `waiting`。要更準需監看 process CPU 或 CLI 的 stderr,成本高,目前不做。Codex 已改用 `task_started`/`task_complete` 事件繞過這個問題。

## 還沒做

- 沉桌面背景層(見 #1)
- 視窗大小 persist
- 真實 sprite 美術(目前 emoji placeholder)
- token 成本換算(需 pricing table)
- 全域 hotkey 切釘選模式
