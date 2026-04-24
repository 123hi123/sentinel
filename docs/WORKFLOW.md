# Sentinel — 開發工作流程指南

## 文件清單

```
sentinel/
├── PROJECT_SPEC.md      ← 整體架構和設計決策（兩邊都要讀）
├── FRONTEND_BRIEF.md    ← 前端設計規格（給 Claude Design 用）
├── BACKEND_SPEC.md      ← 後端架構規格（給 Claude Code 用）
├── schema.graphql       ← GraphQL schema（前後端共用合約）
└── WORKFLOW.md          ← 本文件
```

---

## Step 1：用 Claude Design 做前端

### 操作方式

1. 打開 claude.ai
2. 開一個新對話
3. 貼上以下 prompt，並附上 `FRONTEND_BRIEF.md` 的內容：

```
請根據以下 Design Brief 為我建立一個完整的 HTML 單頁應用。
產出一個包含 HTML + CSS + JS 的完整 .html 檔案（作為 Artifact）。

要求：
1. 使用內建的 Mock 資料展示完整 UI
2. 先完成「報告完成」狀態的 UI（最複雜）
3. 然後是「掃描中」狀態（即時 log + 進度）
4. 最後是「待機」狀態（開始按鈕）
5. 設定面板（側邊抽屜）
6. 前端零外部依賴，純原生 HTML/CSS/JS
7. 深色主題為預設
8. 所有 GraphQL 呼叫先用 mock 函式包裝，之後換成真實 fetch 只需改一個地方

以下是完整的 Design Brief：

[在此貼上 FRONTEND_BRIEF.md 的全部內容]
```

### 迭代建議

前端可能需要幾輪迭代。以下是建議的迭代順序：

```
第 1 輪：整體佈局 + 報告完成頁面
  → 確認配色、卡片樣式、Finding 列表是否舒適
  → 「這個卡片的間距太大了，Finding 的標題字體改成 16px」

第 2 輪：掃描中動畫 + 即時 log
  → 確認進度列、log 滾動、統計列
  → 「log 區域的字體改成 JetBrains Mono，行高調到 1.6」

第 3 輪：設定面板
  → 確認 provider 切換邏輯、context window 自動填入
  → 「當選擇 Anthropic 時，model 下拉要預設是 claude-sonnet-4-20250514」

第 4 輪：互動細節 + 主題切換
  → 過渡動畫、hover 效果、響應式、淺色主題
  → 「折疊 Finding 的動畫太快了，改成 300ms」

第 5 輪：Mock ↔ Real 切換機制
  → 確認 GraphQL client 層可以一鍵切換
```

### 產出

完成後，從 Artifact 下載 `index.html` 檔案，放到：
```
sentinel/frontend/index.html
```

---

## Step 2：用 Claude Code 做後端

### 準備工作

1. 在你的 Arch 機器上建立專案目錄：
```bash
mkdir -p ~/projects/sentinel
cd ~/projects/sentinel
```

2. 把所有 spec 文件放進去：
```bash
# 把下載的文件放到專案根目錄
# PROJECT_SPEC.md, BACKEND_SPEC.md, schema.graphql, WORKFLOW.md
# 以及 frontend/index.html（從 Step 1 拿到的）
mkdir -p frontend prompts baselines
```

3. 啟動 Claude Code：
```bash
cd ~/projects/sentinel
claude
```

### 第一個 Prompt（骨架）

```
@PROJECT_SPEC.md @BACKEND_SPEC.md @schema.graphql

請閱讀這三個文件，然後幫我初始化這個 Rust 專案。

第一步：
1. cargo init
2. 設定 Cargo.toml（依賴如 BACKEND_SPEC.md 所列）
3. 建立 src/ 下的模組結構（先建空的 mod.rs 檔案）
4. 實作 src/main.rs：HTTP server + 靜態檔案服務 + GraphQL endpoint
5. 實作 src/graphql/ 的基礎 schema（先回傳假資料）
6. 確認 cargo build 通過
7. 確認 http://127.0.0.1:3000 能載入 frontend/index.html
8. 確認 POST /graphql 能回應 config query

先做這些，不要做 LLM 或 tool 的部分。
```

### 第二個 Prompt（LLM Provider）

```
現在實作 LLM provider 層。

1. 實作 src/llm/provider.rs 的 trait
2. 實作 src/llm/anthropic.rs（Anthropic API client）
   - 支持 tool_use
   - 支持 streaming（SSE）
   - 正確處理 API key header
3. 實作 src/llm/openai_compat.rs
   - 可配置 base_url
   - 自動轉換 tool schema 格式
4. 寫一個簡單的整合測試：用 Anthropic API 發一條 "hello" 確認能打通

我的 API key 環境變數是 ANTHROPIC_API_KEY。
不要 hardcode 任何 key。
```

### 第三個 Prompt（工具系統）

```
現在實作工具系統。

1. src/tools/registry.rs — Tool 定義和查找
2. src/tools/executor.rs — 安全執行層（帶封鎖清單）
3. src/tools/sanitizer.rs — 輸出消毒 + prompt injection 偵測
4. 先實作 3 個工具：
   - system_info：OS 版本、核心版本、hostname
   - scan_open_ports：ss -tulpenH 解析為結構化 JSON
   - audit_ssh_config：sshd -T 解析為結構化 JSON

每個工具都要：
- 回傳結構化 JSON
- 有跨平台的指令映射（Linux/macOS/Windows）
- 在我的 Arch 機器上真實執行一次驗證

並且確認封鎖清單確實能擋住寫入指令。
寫個測試：嘗試執行 "rm -rf /" 應該被拒絕。
```

### 第四個 Prompt（Agent Loop）

```
現在實作 Agent orchestrator。

參考 BACKEND_SPEC.md 的 orchestrator pseudocode：
1. src/agent/orchestrator.rs — ReAct loop
2. src/agent/context.rs — Context window 管理 + compaction
3. src/agent/verifier.rs — Finding 驗證（反幻覺）

先用 system_info + scan_open_ports + audit_ssh_config 這三個工具
做一次完整的 end-to-end 測試。

確認：
- Agent 會依序呼叫工具
- Tool output 正確回傳給 LLM
- Findings 寫入 findings.jsonl
- Context compaction 在接近 token 上限時觸發
- 前端 SSE 能即時收到更新

先用 Anthropic API 測試。
```

### 後續 Prompts（逐步補全）

```
# 補全工具集（每次加 2-3 個）
加入以下工具並測試：check_firewall, list_users, check_sudo_config

# CVE 查詢
加入 OSV API 整合，讓 audit_packages 可以查詢已安裝套件的 CVE

# 報告產生
實作 reporter.rs，讓 Agent 完成掃描後產出結構化報告，
並串接 GraphQL 的 report query

# 匯出功能
實作 exportReport mutation，支持 JSON 和 HTML 格式

# Windows 支持
為所有工具加入 Windows PowerShell 指令映射
```

---

## Step 3：前後端整合驗證

### 回到 Claude Code

```
前端已經完成（frontend/index.html），
後端也已經能跑了。

請幫我做前後端整合：
1. 確認前端的 GraphQL client 指向 http://127.0.0.1:3000/graphql
2. 把前端的 mock 模式切換為真實 API 呼叫
3. 測試完整流程：
   - 載入頁面 → 設定 API key → 開始掃描 → 即時更新 → 查看報告
4. 修復任何 CORS 或資料格式不匹配的問題
```

---

## 常見問題

### Q: Claude Code 的 context 不夠放完整 spec 怎麼辦？
用 `@` 引用文件而不是貼全文。Claude Code 會自動讀取文件內容。
如果還是太長，可以分模組開發：每次只引用相關的 spec 段落。

### Q: 前端需要修改怎麼辦？
小修改直接在 Claude Code 裡改 `frontend/index.html`。
大改回到 claude.ai，描述你要什麼改動，重新產 Artifact。

### Q: 如何測試 Windows 相容性？
在 WSL 2 或 Windows VM 裡跑。
PowerShell 指令可以先用 `which powershell` 或 `which pwsh` 偵測。
開發階段先確保 Linux 完全能跑，再適配其他平台。

### Q: API key 安全性？
- API key 只存在 Rust 後端記憶體中（或 config.json）
- 前端透過 GraphQL mutation 傳送，後端收到後不再回傳
- GraphQL 的 `config.apiKeySet` 只回傳 boolean，不回傳實際 key
- 未來可加密儲存（keyring / OS credential store）
