# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## 專案定位

Sentinel — 一個 **read-only 的 AI 驅動個人電腦資安審計工具**。Rust 後端 + 純 CDN React 前端。

詳細規格：@docs/PROJECT_SPEC.md @docs/BACKEND_SPEC.md @docs/FRONTEND_BRIEF.md @docs/WORKFLOW.md
產品需求（掃描深度等級與使用情境）：@todo

## 啟動與部署

Sentinel 由 user-level systemd 常駐：`~/.config/systemd/user/sentinel.service`（`ExecStart=run.sh` → `cargo run --release`）。

**改動 Rust 程式碼、`run.sh` 或任何影響執行時行為的檔案後，必須透過 systemctl 重啟部署**，不要直接跑 `./run.sh` 或 `cargo run`（會跟常駐實例搶 :3000）。

```bash
systemctl --user restart sentinel    # 重啟（cargo 會自動判斷是否重新編譯）
systemctl --user status sentinel     # 查看狀態
journalctl --user -u sentinel -f     # 即時日誌（Ctrl-C 離開）
```

編譯失敗 → service 進 `failed`、錯誤寫入 journal；代碼未動時 cargo 會 skip build 直接跑既有 binary。開機自啟與 linger 已啟用，登出不會被殺。

一次性除錯才直接跑 `./run.sh` — 記得先 `systemctl --user stop sentinel` 釋放 :3000。

## Rust 驗證鏈（back/）

改動 Rust 後依序跑以下，任何一步紅了就停下來修：

```
cargo check          # 型別
cargo clippy         # 常見錯誤與改進
cargo fmt --check    # 格式
cargo test           # 測試（目前 stub，有 test 才跑）
```

或直接呼叫 `/verify` skill。

## 關鍵設計約束（不可違反）

1. **Read-only 原則**：agent 絕不對 host 寫入。`tools/executor.rs` 必須強制白名單，拒絕 write-like 操作（例如 `rm`, `mv`, `chmod`, `chown`, `systemctl start/stop`, shell redirection, 管線改檔）。唯一允許寫的位置：`back/data/`（Sentinel 自己的 runtime 狀態）與 `front/uploads/`。

2. **Prompt injection 防禦**：LLM 收到的所有工具輸出必須包在 `<tool_output trust="none">...</tool_output>` 之中，由 `tools/sanitizer.rs` 處理。不可讓 LLM 直接看到未包裹的 raw stdout。`sanitizer` 的防護邏輯不可被繞過或移除。

3. **Findings 必須有 evidence**：每個 finding 在 `findings/store.rs` 持久化時都要附帶原始 evidence（哪個 collector、哪條指令、哪段輸出）。禁止 LLM 幻視 finding，schema 見 @docs/finding_schema.json。

4. **`token.md` 是真實 secret**：內含可用的 Telegram Bot Token 和 Chat ID。**不要讀取、引用、複製其內容到其他檔案**，不要在 commit message 或 PR 中出現。需要範例 token 請用佔位符（例如 `YOUR_TELEGRAM_BOT_TOKEN`）。

## 前端（front/）

純 HTML + Vanilla JS + Babel standalone + React 18 CDN 引入。**沒有 Vite / Webpack / npm scripts**。直接編輯 `.jsx` 檔，用瀏覽器開 `front/Sentinel.html` 即可測試。狀態儲在 `localStorage`（key 前綴 `sentinel.`）。

### 目錄鐵律（不可違反）

**前端檔案一律住在專案根的 `front/`，後端只放在 `back/`。** 兩者職責分離，不可互相嵌套。

- 後端由 `back/src/main.rs` 以 `ServeDir::new("../front")` 供靜態檔案（相對於 systemd 的 `WorkingDirectory=back/`）。
- **絕對不要**在 `back/` 裡建立 `frontend/`、`static/`、`public/` 之類的前端目錄，也不要在 `front/` 裡放 Rust 程式。過去曾因為 `back/frontend/` 與 `front/` 並存且兩邊內容不同步，造成「改 jsx 看不到效果」的 debug 陷阱。
- 改 `.jsx` / `.html` / `.css` **不需要重啟** service —— `ServeDir` 每次 request 會讀磁碟，重新整理瀏覽器即可（回應 header 已 `no-cache`）。若改了 `ServeDir` 路徑或其他 Rust 程式碼才要走 `systemctl --user restart sentinel`。

## GraphQL

Schema 定義在 @docs/schema.graphql，執行端點由 `back/src/main.rs` 以 `POST /graphql` 暴露。修改 schema 時同步改 `back/src/graphql/` 下對應 resolver。

## Runtime 輸出位置

- `back/data/config.json` — 使用者持久化設定
- `back/data/report-*.json` — 歷史報告
- `front/uploads/` — 上傳的 finding schema 等

這些目錄會產生檔案，屬預期行為，不要誤以為是未清理的垃圾。
