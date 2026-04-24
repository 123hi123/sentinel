# Sentinel — Frontend Design Brief

> **用途：** 將此文件貼給 Claude（claude.ai）作為 Artifact 開發的 prompt context。
> Claude 會根據此文件產出完整的 HTML 前端。

## 設計目標

為 Sentinel（一個 AI 驅動的個人電腦資安審計工具）設計一個單頁 Web 前端。
目標使用者是**非技術人員**——介面必須簡潔、舒適、不嚇人。

## 設計語言

- **風格：** 乾淨、現代、扁平設計。類似 macOS System Settings 或 Windows Security 的調性
- **配色：** 深色主題為主（開發者/資安人員偏好），但支持淺色主題切換
- **字體：** 系統字體堆疊（-apple-system, Segoe UI, sans-serif）+ monospace 用於技術資訊
- **動畫：** 微妙的過渡動畫（300ms ease），掃描進行時有脈衝動畫
- **圖標：** 使用 CSS 或 inline SVG，不依賴外部 icon library

## 頁面結構

### 1. 頂部導航列
- 左側：Sentinel logo（盾牌 icon + 文字）
- 右側：設定齒輪 icon（點擊展開設定面板）

### 2. 設定面板（側邊抽屜或 modal）
```
LLM Provider 設定
├── Provider 選擇：[Anthropic] [OpenAI Compatible] [Claude Code SDK]
├── API Key 輸入框（password type，帶顯示/隱藏切換）
├── API Base URL（OpenAI compatible 時顯示）
├── Model 名稱（下拉選單 + 自訂輸入）
├── Context Window 大小（數字輸入，預設值依 model 自動填入）
│   ├── claude-sonnet-4-20250514: 200000
│   ├── claude-haiku-4-5-20251001: 200000
│   ├── gpt-4o: 128000
│   └── 自訂: [____]
└── 儲存按鈕（設定存 localStorage）

掃描設定
├── 掃描深度：[快速] [標準] [深度]
│   ├── 快速：核心安全檢查（~2 分鐘）
│   ├── 標準：完整 CIS 基線（~5 分鐘）
│   └── 深度：含 CVE 查詢 + rootkit 掃描（~15 分鐘）
└── 平台：自動偵測（顯示當前 OS）
```

### 3. 主畫面 — 三種狀態

#### 狀態 A：待機（尚未掃描）
- 中央大按鈕：「開始安全掃描」（盾牌 icon，帶微妙脈衝動畫暗示可點擊）
- 下方小字：「Sentinel 將以唯讀模式分析你的電腦，不會修改任何設定」
- 如果尚未設定 API Key，按鈕為 disabled 狀態，提示「請先在設定中配置 LLM」

#### 狀態 B：掃描中
- 頂部進度列（非百分比，而是階段式）：
  ```
  [■ 識別] → [■ 暴露面] → [□ 身份] → [□ 完整性] → [□ 漏洞] → [□ 行為] → [□ 報告]
  ```
- 中央區域：即時 log 輸出（終端風格，深色背景 monospace）
  - 顯示當前正在執行的檢查項目
  - 每完成一個 finding 就即時顯示摘要卡片
  - 支持自動滾動 + 手動暫停滾動
- 底部統計列：
  ```
  已發現：3 嚴重 | 5 高危 | 12 中等 | 8 低風險 | 掃描中...
  ```

#### 狀態 C：報告完成
- **總覽區域（頂部）**
  - 安全評分圓環圖（0-100，顏色對應等級）
  - 四個統計卡片：嚴重/高/中/低 數量
  - 掃描時間、檢查項目數、平台資訊

- **發現列表（主區域）**
  - 按嚴重程度分組，可折疊
  - 每個 Finding 卡片包含：
    ```
    [嚴重] SSH 允許 Root 密碼登入
    ────────────────────────────
    PermitRootLogin yes 允許攻擊者直接以 root 身份透過 SSH 登入
    
    📍 /etc/ssh/sshd_config
    🔍 觀測值：permitrootlogin yes
    ✅ 預期值：permitrootlogin no
    📎 CIS 5.2.8 | Lynis SSH-7408
    
    💡 修復建議
    在 /etc/ssh/sshd_config 中設定 PermitRootLogin no
    ────────────────────────────
    [展開詳情] [複製修復指令]
    ```
  - 過濾器：按嚴重度、類別（網路/帳戶/套件/持久化/加密...）

- **底部操作列**
  - [匯出報告 (JSON)] [匯出報告 (HTML)] [重新掃描]

## GraphQL 通訊

前端使用原生 fetch 呼叫 GraphQL endpoint，不需要 Apollo 等 library。

### Queries
```graphql
# 取得掃描狀態
query ScanStatus {
  scanStatus {
    state          # IDLE | SCANNING | COMPLETED | ERROR
    currentPhase   # 當前階段名稱
    phaseProgress  # 完成的階段列表
    findings {     # 已發現的 findings（即時更新）
      id
      severity
      confidence
      category
      title
      description
      evidence { sourceCommand observed expected location }
      references
      recommendation
    }
    stats {
      critical
      high
      medium
      low
      info
      totalChecks
      elapsedSeconds
    }
  }
}

# 取得完整報告
query Report {
  report {
    score          # 0-100
    platform
    scanDate
    findings { ...FindingFields }
    summary        # AI 生成的文字摘要
  }
}

# 取得設定
query Config {
  config {
    provider
    model
    contextWindow
    scanDepth
    detectedPlatform
  }
}
```

### Mutations
```graphql
# 開始掃描
mutation StartScan($depth: ScanDepth!) {
  startScan(depth: $depth) {
    success
    scanId
    error
  }
}

# 更新設定
mutation UpdateConfig($input: ConfigInput!) {
  updateConfig(input: $input) {
    success
    error
  }
}

# 匯出報告
mutation ExportReport($format: ExportFormat!) {
  exportReport(format: $format) {
    success
    downloadUrl
    error
  }
}
```

### Subscriptions（使用 SSE 實現）
```graphql
# 即時掃描更新
subscription ScanUpdates($scanId: ID!) {
  scanUpdates(scanId: $scanId) {
    type           # PHASE_CHANGE | FINDING | LOG | COMPLETE | ERROR
    phase
    finding { ...FindingFields }
    logMessage
    stats { critical high medium low info }
  }
}
```

## 前端實作要求

### 技術約束
- **單一 HTML 檔案**（HTML + CSS + JS all-in-one）
- **零外部依賴**（no npm, no CDN libraries）
- **原生 JS**（no React, no Vue）
- **CSS Variables** 實現主題切換
- **GraphQL 使用原生 fetch**

### Responsive
- 桌面優先（1200px+）
- 支持平板（768px+）
- 手機上可讀但非主要目標

### 無障礙
- 語義化 HTML（nav, main, section, article）
- ARIA labels for 所有互動元素
- 鍵盤導航支持
- 對比度符合 WCAG AA

### 效能
- 掃描 log 區域使用虛擬滾動或限制 DOM 節點數（最多保留 200 條）
- Finding 列表使用懶渲染（折疊的不渲染內容）
- SSE 連接自動重連

## 配色方案

### 深色主題（預設）
```css
:root[data-theme="dark"] {
  --bg-primary: #0d1117;
  --bg-secondary: #161b22;
  --bg-tertiary: #21262d;
  --text-primary: #e6edf3;
  --text-secondary: #8b949e;
  --text-tertiary: #484f58;
  --border: #30363d;
  --accent: #58a6ff;

  --severity-critical: #ff6b6b;
  --severity-high: #ff922b;
  --severity-medium: #ffd43b;
  --severity-low: #69db7c;
  --severity-info: #74c0fc;

  --score-good: #40c057;      /* 80-100 */
  --score-fair: #ffd43b;      /* 60-79 */
  --score-poor: #ff922b;      /* 40-59 */
  --score-critical: #ff6b6b;  /* 0-39 */
}
```

### 淺色主題
```css
:root[data-theme="light"] {
  --bg-primary: #ffffff;
  --bg-secondary: #f6f8fa;
  --bg-tertiary: #eaeef2;
  --text-primary: #1f2328;
  --text-secondary: #656d76;
  --text-tertiary: #8b949e;
  --border: #d0d7de;
  --accent: #0969da;
  /* severity colors 同上但略深 */
}
```

## Mock 資料

前端應內建 mock 模式（當後端未連接時自動啟用），用假資料展示完整 UI。
Mock 資料範例：

```javascript
const MOCK_FINDINGS = [
  {
    id: "SSH-7408-PermitRootLogin",
    severity: "critical",
    confidence: "confirmed",
    category: "auth",
    title: "SSH 允許 Root 密碼登入",
    description: "PermitRootLogin yes 允許攻擊者直接以 root 身份透過 SSH 登入系統",
    evidence: {
      sourceCommand: "sshd -T | grep permitrootlogin",
      observed: "permitrootlogin yes",
      expected: "permitrootlogin no",
      location: "/etc/ssh/sshd_config"
    },
    references: ["CIS 5.2.8", "Lynis SSH-7408", "CWE-284"],
    recommendation: "在 /etc/ssh/sshd_config 中設定 PermitRootLogin no，然後執行 sudo systemctl restart sshd"
  },
  {
    id: "FW-0001-NoFirewall",
    severity: "high",
    confidence: "confirmed",
    category: "network",
    title: "未啟用防火牆",
    description: "系統未啟用任何防火牆服務（nftables/iptables/ufw/firewalld），所有網路連接埠直接暴露",
    evidence: {
      sourceCommand: "systemctl is-active nftables iptables ufw firewalld",
      observed: "inactive inactive inactive inactive",
      expected: "至少一個防火牆服務為 active",
      location: "systemd"
    },
    references: ["CIS 3.5.1", "Lynis FIRE-4512"],
    recommendation: "安裝並啟用 nftables：sudo pacman -S nftables && sudo systemctl enable --now nftables"
  },
  {
    id: "PKG-0042-OutdatedKernel",
    severity: "high",
    confidence: "confirmed",
    category: "packages",
    title: "Linux 核心有未修補的 CVE",
    description: "目前運行的核心版本存在已知安全漏洞",
    evidence: {
      sourceCommand: "arch-audit --json",
      observed: "linux 6.8.1-arch1-1: CVE-2024-XXXX (High)",
      expected: "linux >= 6.8.2",
      location: "pacman"
    },
    references: ["CVE-2024-XXXX", "ASA-202403-1"],
    recommendation: "執行 sudo pacman -Syu 更新系統"
  },
  {
    id: "SUID-0003-SuspiciousBinary",
    severity: "medium",
    confidence: "likely",
    category: "filesystem",
    title: "非標準路徑發現 SUID 執行檔",
    description: "在非系統路徑下發現具有 SUID 位元的執行檔，可能為提權攻擊遺留",
    evidence: {
      sourceCommand: "find / -xdev -perm -4000 -type f",
      observed: "/opt/custom-tool/helper (SUID, owner=root)",
      expected: "SUID 檔案僅在 /usr/bin, /usr/sbin, /usr/lib",
      location: "/opt/custom-tool/helper"
    },
    references: ["CIS 6.1.13", "MITRE T1548.001"],
    recommendation: "確認 /opt/custom-tool/helper 的用途，若非必要請移除 SUID：sudo chmod u-s /opt/custom-tool/helper"
  },
  {
    id: "CRYPTO-0001-NoDiskEncrypt",
    severity: "medium",
    confidence: "confirmed",
    category: "encryption",
    title: "磁碟未加密",
    description: "系統根分區未使用 LUKS 加密，實體存取可直接讀取所有資料",
    evidence: {
      sourceCommand: "lsblk -o NAME,FSTYPE,MOUNTPOINT | grep -E 'crypt|luks'",
      observed: "（無輸出）",
      expected: "根分區應為 crypto_LUKS 類型",
      location: "/dev/sda2"
    },
    references: ["CIS 1.4.2"],
    recommendation: "建議在下次系統安裝時啟用 LUKS 全碟加密"
  },
  {
    id: "KERN-6000-ASLR",
    severity: "low",
    confidence: "confirmed",
    category: "kernel",
    title: "ASLR 等級未設為最高",
    description: "kernel.randomize_va_space 為 1（部分隨機化），建議設為 2（完全隨機化）",
    evidence: {
      sourceCommand: "sysctl kernel.randomize_va_space",
      observed: "kernel.randomize_va_space = 1",
      expected: "kernel.randomize_va_space = 2",
      location: "/proc/sys/kernel/randomize_va_space"
    },
    references: ["CIS 1.5.3", "Lynis KRNL-6000"],
    recommendation: "echo 'kernel.randomize_va_space = 2' | sudo tee /etc/sysctl.d/51-aslr.conf && sudo sysctl -p"
  }
];
```

## 與 Claude 溝通的 Prompt

把此文件貼給 Claude 時，在最前面加上：

```
請根據以下 Design Brief 為我建立一個完整的 HTML 單頁應用。
產出一個包含 HTML + CSS + JS 的完整 .html 檔案。
使用內建的 Mock 資料展示完整 UI，包括三種狀態（待機、掃描中、報告完成）。
先實作報告完成狀態的 UI，因為這是最複雜也最重要的頁面。
前端必須零外部依賴。
```
