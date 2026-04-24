// Mock data — findings, reports, chat seed responses.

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
      location: "/etc/ssh/sshd_config",
    },
    references: ["CIS 5.2.8", "Lynis SSH-7408", "CWE-284"],
    recommendation: "在 /etc/ssh/sshd_config 中設定 PermitRootLogin no，然後執行 sudo systemctl restart sshd",
  },
  {
    id: "FW-0001-NoFirewall",
    severity: "high",
    confidence: "confirmed",
    category: "network",
    title: "未啟用防火牆",
    description: "系統未啟用任何防火牆服務（nftables / iptables / ufw / firewalld），所有網路連接埠直接暴露於外部",
    evidence: {
      sourceCommand: "systemctl is-active nftables iptables ufw firewalld",
      observed: "inactive  inactive  inactive  inactive",
      expected: "至少一個防火牆服務為 active",
      location: "systemd",
    },
    references: ["CIS 3.5.1", "Lynis FIRE-4512"],
    recommendation: "安裝並啟用 nftables：sudo pacman -S nftables && sudo systemctl enable --now nftables",
  },
  {
    id: "PKG-0042-OutdatedKernel",
    severity: "high",
    confidence: "confirmed",
    category: "packages",
    title: "Linux 核心有未修補的 CVE",
    description: "目前運行的核心版本存在 1 個已知高危安全漏洞",
    evidence: {
      sourceCommand: "arch-audit --json",
      observed: "linux 6.8.1-arch1-1: CVE-2024-26789 (High)",
      expected: "linux >= 6.8.2",
      location: "pacman",
    },
    references: ["CVE-2024-26789", "ASA-202403-1"],
    recommendation: "執行 sudo pacman -Syu 更新系統至最新版本",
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
      location: "/opt/custom-tool/helper",
    },
    references: ["CIS 6.1.13", "MITRE T1548.001"],
    recommendation: "確認 /opt/custom-tool/helper 的用途，若非必要請移除 SUID：sudo chmod u-s /opt/custom-tool/helper",
  },
  {
    id: "CRYPTO-0001-NoDiskEncrypt",
    severity: "medium",
    confidence: "confirmed",
    category: "encryption",
    title: "磁碟未加密",
    description: "系統根分區未使用 LUKS 加密，實體存取可直接讀取所有資料",
    evidence: {
      sourceCommand: "lsblk -o NAME,FSTYPE,MOUNTPOINT",
      observed: "（未偵測到 crypto_LUKS 分區）",
      expected: "根分區應為 crypto_LUKS 類型",
      location: "/dev/sda2",
    },
    references: ["CIS 1.4.2"],
    recommendation: "建議在下次系統安裝時啟用 LUKS 全碟加密",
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
      location: "/proc/sys/kernel/randomize_va_space",
    },
    references: ["CIS 1.5.3", "Lynis KRNL-6000"],
    recommendation: "echo 'kernel.randomize_va_space = 2' | sudo tee /etc/sysctl.d/51-aslr.conf && sudo sysctl -p",
  },
  {
    id: "AUDIT-0010-NoAuditd",
    severity: "low",
    confidence: "confirmed",
    category: "logging",
    title: "auditd 未執行",
    description: "系統未啟用 auditd 服務，無法記錄關鍵安全事件",
    evidence: {
      sourceCommand: "systemctl is-active auditd",
      observed: "inactive",
      expected: "active",
      location: "systemd",
    },
    references: ["CIS 4.1.1.1"],
    recommendation: "sudo systemctl enable --now auditd",
  },
];

const MOCK_HISTORY = [
  {
    id: "r-20260420-0942",
    prompt: "完整系統安全審計",
    date: new Date(2026, 3, 20, 9, 42),
    score: 62,
    depth: "standard",
    findings: MOCK_FINDINGS,
    summary:
      "你的系統整體安全狀況為「需改善」。發現 1 個嚴重、2 個高風險問題，最需要立即處理的是 SSH 允許 root 密碼登入。此外建議儘快啟用防火牆並更新核心。",
  },
  {
    id: "r-20260418-2215",
    prompt: "只檢查網路相關設定",
    date: new Date(2026, 3, 18, 22, 15),
    score: 74,
    depth: "fast",
    findings: MOCK_FINDINGS.filter((f) => ["network", "auth"].includes(f.category)),
    summary: "網路相關設定大致良好，但仍有 1 個嚴重 SSH 設定問題與未啟用的防火牆需要處理。",
  },
  {
    id: "r-20260415-1108",
    prompt: "重點看套件與 CVE",
    date: new Date(2026, 3, 15, 11, 8),
    score: 81,
    depth: "deep",
    findings: MOCK_FINDINGS.filter((f) => ["packages", "kernel"].includes(f.category)),
    summary: "套件與核心大致為最新狀態，僅發現 1 個未修補的 CVE 需盡快更新。",
  },
  {
    id: "r-20260408-1620",
    prompt: "完整系統安全審計",
    date: new Date(2026, 3, 8, 16, 20),
    score: 45,
    depth: "deep",
    findings: [...MOCK_FINDINGS, {
      id: "PERS-0001-CronJob",
      severity: "high",
      confidence: "likely",
      category: "persistence",
      title: "可疑 cron 排程",
      description: "/etc/cron.d/ 下發現非套件管理的排程檔案",
      evidence: {
        sourceCommand: "ls -la /etc/cron.d/",
        observed: "update-helper (非套件所有)",
        expected: "所有檔案皆由套件管理器追蹤",
        location: "/etc/cron.d/update-helper",
      },
      references: ["MITRE T1053.003"],
      recommendation: "檢視 /etc/cron.d/update-helper 內容並確認其來源",
    }],
    summary: "系統處於高風險狀態，發現多項嚴重與高風險問題，並有可疑的持久化機制。",
  },
  {
    id: "r-20260325-0830",
    prompt: "Quick morning check",
    date: new Date(2026, 2, 25, 8, 30),
    score: 88,
    depth: "fast",
    findings: MOCK_FINDINGS.slice(5),
    summary: "系統整體安全良好，只有少數低風險項目可以調整以進一步強化防禦。",
  },
];

const PROMPT_CHIPS = [
  { label: "完整系統安全審計", icon: "Shield" },
  { label: "只檢查網路與防火牆", icon: "Wifi" },
  { label: "重點看 SSH 設定", icon: "Lock" },
  { label: "找可疑的 SUID 檔案", icon: "File" },
  { label: "查 CVE 與過期套件", icon: "Package" },
];

const SEVERITY_LABELS = {
  critical: "嚴重",
  high: "高危",
  medium: "中等",
  low: "低風險",
};

const CATEGORY_LABELS = {
  auth: "身份驗證",
  network: "網路",
  packages: "套件",
  filesystem: "檔案系統",
  encryption: "加密",
  kernel: "核心",
  logging: "日誌",
  persistence: "持久化",
};

function scoreLevel(s) {
  if (s >= 80) return "good";
  if (s >= 60) return "fair";
  if (s >= 40) return "poor";
  return "critical";
}

function scoreLabel(s) {
  if (s >= 80) return "良好";
  if (s >= 60) return "需改善";
  if (s >= 40) return "欠佳";
  return "嚴重";
}

function formatDate(d) {
  if (!(d instanceof Date)) d = new Date(d);
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `${y}-${m}-${day} ${hh}:${mm}`;
}

function groupHistoryByDate(items) {
  const now = new Date();
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const yesterday = new Date(today.getTime() - 86400000);
  const weekAgo = new Date(today.getTime() - 7 * 86400000);
  const groups = { "今天": [], "昨天": [], "本週稍早": [], "更早": [] };
  for (const it of items) {
    const d = new Date(it.date);
    if (d >= today) groups["今天"].push(it);
    else if (d >= yesterday) groups["昨天"].push(it);
    else if (d >= weekAgo) groups["本週稍早"].push(it);
    else groups["更早"].push(it);
  }
  return Object.entries(groups).filter(([, arr]) => arr.length > 0);
}

// Keyword-based mock chat responses.
const CHAT_RESPONSES = [
  {
    match: /ssh|root|permitroot/i,
    text:
`關於這份報告裡的 SSH 設定問題——這是整份報告中最嚴重的一項。

**為什麼這很危險？**
PermitRootLogin yes 表示任何人只要猜到 root 密碼就能直接以最高權限登入你的電腦。自動化的暴力破解腳本每天都在嘗試這種登入。

**立即修復（建議）：**
\`\`\`
sudo sed -i 's/^#\\?PermitRootLogin.*/PermitRootLogin no/' /etc/ssh/sshd_config
sudo systemctl restart sshd
\`\`\`

修復後再執行一次掃描就會看到這一項被解決。`,
  },
  {
    match: /防火牆|firewall|nftables|ufw/i,
    text:
`你目前沒有啟用任何防火牆。對於桌上型 Linux 來說，最簡單的做法是用 nftables：

\`\`\`
sudo pacman -S nftables
sudo systemctl enable --now nftables
\`\`\`

預設規則會阻擋所有外部連入，但允許所有連出與回應——這對個人電腦來說剛好夠用。

如果你偏好互動式設定工具，\`ufw\` 也是一個友善選擇。`,
  },
  {
    match: /cve|核心|kernel|更新/i,
    text:
`目前偵測到的 CVE-2024-26789 是 Linux 核心的一個 use-after-free 漏洞，嚴重等級為 High。

**修復方式：**
\`\`\`
sudo pacman -Syu
\`\`\`

更新後請**重新開機**讓新核心生效，否則你仍在舊核心上運行。

如果你想先看看更新會動到哪些套件：
\`\`\`
pacman -Qu
\`\`\``,
  },
  {
    match: /suid|提權|/i,
    text:
`關於 \`/opt/custom-tool/helper\` 這個 SUID 檔案——這不一定是惡意的，但值得確認。

**先看看它是什麼：**
\`\`\`
file /opt/custom-tool/helper
stat /opt/custom-tool/helper
\`\`\`

**如果你不認得它或不需要它的 SUID 權限：**
\`\`\`
sudo chmod u-s /opt/custom-tool/helper
\`\`\`

這不會刪除檔案，只會移除提權能力，所以如果之後發現需要它你可以隨時加回去。`,
  },
  {
    match: /加密|luks|disk/i,
    text:
`你的磁碟目前沒有加密。這代表如果有人拿走你的電腦或硬碟，所有資料（包括瀏覽器密碼、SSH 金鑰、文件）都能被讀取。

可惜的是 **LUKS 全碟加密不能在已安裝的系統上啟用**——它需要在安裝時設定。

**短期替代方案：**
- 重要目錄用 \`gocryptfs\` 或 \`cryfs\` 建立加密掛載點
- 備份時用 \`age\` 或 \`rclone crypt\` 加密

下次重灌時請在 installer 裡勾選加密選項。`,
  },
  {
    match: /摘要|summary|總結|整體/i,
    text:
`這份報告的核心結論：

• **最急迫的一項**是 SSH 允許 root 登入——這需要幾分鐘就能修復，但影響非常大
• **其次**是防火牆沒有啟用，這也是幾分鐘的工作
• **中期**處理磁碟加密（需要下次重灌）
• **低優先**可以調整 ASLR 與啟用 auditd

建議你先花 10 分鐘處理前兩項，你的安全評分會從 62 直接跳到 80 以上。`,
  },
];

function mockChatReply(q) {
  for (const r of CHAT_RESPONSES) {
    if (r.match.test(q)) return r.text;
  }
  return `這是個好問題。根據這份報告，我看到的情況是：

你提到的部分，我需要再看一次完整的掃描細節才能給出精確的答案。不過從目前這份報告來看，建議你先把「嚴重」與「高危」等級的 ${MOCK_FINDINGS.filter(f => f.severity === 'critical' || f.severity === 'high').length} 項問題處理完，其他的可以排入後續的維護清單。

有沒有哪一項具體你想深入了解？例如 SSH、防火牆、或是 CVE 修補？`;
}

window.SENTINEL = {
  MOCK_FINDINGS,
  MOCK_HISTORY,
  PROMPT_CHIPS,
  SEVERITY_LABELS,
  CATEGORY_LABELS,
  scoreLevel,
  scoreLabel,
  formatDate,
  groupHistoryByDate,
  mockChatReply,
};
