// Report view + chat panel
const { useEffect: useEffectR, useMemo, useRef: useRefR, useState: useStateR } = React;

function ScoreRing({ score }) {
  const r = 60;
  const c = 2 * Math.PI * r;
  const pct = Math.max(0, Math.min(100, score)) / 100;
  const level = window.SENTINEL.scoreLevel(score);
  const color = {
    good: "var(--score-good)",
    fair: "var(--score-fair)",
    poor: "var(--score-poor)",
    critical: "var(--score-critical)",
  }[level];
  return (
    <div className="score-ring">
      <svg viewBox="0 0 140 140">
        <circle className="score-ring-track" cx="70" cy="70" r={r} strokeWidth="10" />
        <circle
          className="score-ring-fill"
          cx="70" cy="70" r={r}
          strokeWidth="10"
          stroke={color}
          strokeDasharray={c}
          strokeDashoffset={c * (1 - pct)}
        />
      </svg>
      <div className="score-ring-content">
        <div className="score-num" style={{ color }}>{score}</div>
        <div className="score-label">{window.SENTINEL.scoreLabel(score)}</div>
      </div>
    </div>
  );
}

function Finding({ finding, defaultOpen }) {
  const [open, setOpen] = useStateR(!!defaultOpen);
  const [copied, setCopied] = useStateR(false);
  const [cardCopied, setCardCopied] = useStateR(false);

  const copy = () => {
    navigator.clipboard?.writeText(finding.recommendation).catch(() => {});
    setCopied(true);
    setTimeout(() => setCopied(false), 1600);
  };

  const copyCard = () => {
    const L = window.SENTINEL.SEVERITY_LABELS;
    const C = window.SENTINEL.CATEGORY_LABELS;
    const lines = [
      `[${L[finding.severity]}] ${finding.title}`,
      "─".repeat(40),
      finding.description,
      "",
      `ID:       ${finding.id}`,
      `類別:     ${C[finding.category] || finding.category}`,
      `信心度:   ${finding.confidence}`,
      `位置:     ${finding.evidence.location}`,
      `檢查指令: $ ${finding.evidence.sourceCommand}`,
      `觀測值:   ${finding.evidence.observed}`,
      `預期值:   ${finding.evidence.expected}`,
      `參考:     ${finding.references.join(", ")}`,
      "",
      "修復建議：",
      finding.recommendation,
    ];
    navigator.clipboard?.writeText(lines.join("\n")).catch(() => {});
    setCardCopied(true);
    setTimeout(() => setCardCopied(false), 1600);
  };

  return (
    <article className={`finding ${open ? "open" : ""}`} data-sev={finding.severity}>
      <button className="finding-head" onClick={() => setOpen(!open)} aria-expanded={open}>
        <span className="finding-badge" data-sev={finding.severity}>
          {window.SENTINEL.SEVERITY_LABELS[finding.severity]}
        </span>
        <div className="finding-title-col">
          <h3 className="finding-title">{finding.title}</h3>
          <p className="finding-desc">{finding.description}</p>
        </div>
        <span className="finding-chev"><Icon.ChevronRight /></span>
      </button>

      {open && (
        <div className="finding-body">
          <div className="finding-body-grid">
            <div className="finding-body-label">位置</div>
            <div className="finding-body-value mono">{finding.evidence.location}</div>

            <div className="finding-body-label">檢查指令</div>
            <div className="finding-body-value mono">$ {finding.evidence.sourceCommand}</div>

            <div className="finding-body-label">證據</div>
            <div className="finding-diff">
              <div className="finding-diff-row" data-kind="observed">
                <span className="finding-diff-marker">觀測</span>
                <div className="finding-diff-content">{finding.evidence.observed}</div>
              </div>
              <div className="finding-diff-row" data-kind="expected">
                <span className="finding-diff-marker">預期</span>
                <div className="finding-diff-content">{finding.evidence.expected}</div>
              </div>
            </div>

            <div className="finding-body-label">參考</div>
            <div className="finding-refs">
              {finding.references.map((r) => (
                <span key={r} className="finding-ref">{r}</span>
              ))}
            </div>

            <div className="finding-body-label">修復建議</div>
            <div>
              <div className="finding-rec">
                <div className="finding-rec-title">
                  <Icon.Sparkle />
                  <span>SENTINEL 建議</span>
                </div>
                {finding.recommendation}
              </div>
              <div className="finding-actions">
                <button className="finding-action" onClick={copy}>
                  {copied ? <Icon.Check /> : <Icon.Copy />}
                  <span>{copied ? "已複製" : "複製修復指令"}</span>
                </button>
                <button className="finding-action" onClick={copyCard}>
                  {cardCopied ? <Icon.Check /> : <Icon.Copy />}
                  <span>{cardCopied ? "已複製" : "複製整張卡片"}</span>
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </article>
  );
}

function ChatPanel({ report, onAsk }) {
  const [msgs, setMsgs] = useStateR([
    {
      role: "ai",
      text: `你可以針對這份掃描報告（${window.SENTINEL.formatDate(report.date)}）問我任何問題，像是：

• 哪一項最急迫？
• SSH 問題該怎麼修？
• 修完之後分數會變多高？`,
    },
  ]);
  const [input, setInput] = useStateR("");
  const [thinking, setThinking] = useStateR(false);
  const scrollRef = useRefR(null);

  useEffectR(() => {
    // reset when report changes
    setMsgs([
      {
        role: "ai",
        text: `這份報告發現 ${report.findings.length} 項問題，安全評分 ${report.score}。有什麼想問的嗎？`,
      },
    ]);
  }, [report.id]);

  useEffectR(() => {
    if (scrollRef.current) scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
  }, [msgs, thinking]);

  const buildReportContext = () => {
    const lines = [];
    lines.push(`安全評分: ${report.score}/100`);
    lines.push(`掃描時間: ${window.SENTINEL.formatDate(report.date)}`);
    lines.push(`掃描深度: ${report.depth}`);
    if (report.summary) lines.push(`摘要: ${report.summary}`);
    lines.push(`\n發現項目 (${report.findings.length} 項):`);
    for (const f of report.findings) {
      lines.push(`- [${f.severity.toUpperCase()}] ${f.title} (${f.id})`);
      lines.push(`  描述: ${f.description}`);
      lines.push(`  指令: ${f.evidence?.sourceCommand || "N/A"}`);
      lines.push(`  觀測: ${f.evidence?.observed || "N/A"}`);
      lines.push(`  預期: ${f.evidence?.expected || "N/A"}`);
      lines.push(`  位置: ${f.evidence?.location || "N/A"}`);
      lines.push(`  建議: ${f.recommendation}`);
      if (f.references?.length) lines.push(`  參考: ${f.references.join(", ")}`);
    }
    return lines.join("\n");
  };

  const send = async (text) => {
    const q = (text || input).trim();
    if (!q || thinking) return;
    setMsgs((m) => [...m, { role: "user", text: q }]);
    setInput("");
    setThinking(true);

    try {
      const ctx = buildReportContext();
      const reply = await window.SentinelAPI.askQuestion(q, ctx);
      setMsgs((m) => [...m, { role: "ai", text: reply }]);
    } catch (e) {
      setMsgs((m) => [...m, { role: "ai", text: `抱歉，無法取得回答：${e.message}` }]);
    } finally {
      setThinking(false);
    }
  };

  const suggestions = [
    "這份報告最急迫的是什麼？",
    "SSH 問題該怎麼修？",
    "幫我解釋 CVE 那一項",
  ];

  const renderText = (t) => {
    // Very small markdown-ish: code fences + inline code + bold
    const parts = [];
    const regex = /```([\s\S]*?)```/g;
    let last = 0;
    let m;
    let i = 0;
    while ((m = regex.exec(t)) !== null) {
      if (m.index > last) {
        parts.push(<span key={i++}>{inlineMd(t.slice(last, m.index), i)}</span>);
      }
      parts.push(<pre key={i++}>{m[1].trim()}</pre>);
      last = m.index + m[0].length;
    }
    if (last < t.length) parts.push(<span key={i++}>{inlineMd(t.slice(last), i)}</span>);
    return parts;
  };

  function inlineMd(s, baseKey) {
    const nodes = [];
    const re = /(\*\*[^*]+\*\*|`[^`]+`)/g;
    let last = 0;
    let m;
    let j = 0;
    while ((m = re.exec(s)) !== null) {
      if (m.index > last) nodes.push(s.slice(last, m.index));
      if (m[0].startsWith("**")) {
        nodes.push(<strong key={`${baseKey}-${j++}`}>{m[0].slice(2, -2)}</strong>);
      } else {
        nodes.push(<code key={`${baseKey}-${j++}`}>{m[0].slice(1, -1)}</code>);
      }
      last = m.index + m[0].length;
    }
    if (last < s.length) nodes.push(s.slice(last));
    return nodes;
  }

  return (
    <section className="chat-panel" aria-label="針對報告的問答">
      <div className="chat-header">
        <h3><Icon.MessageSquare /> 針對這份報告提問</h3>
        <div className="chat-header-sub">AI 會根據這份報告的資料回答</div>
      </div>

      <div className="chat-messages" ref={scrollRef}>
        {msgs.map((m, i) => (
          <div key={i} className={`chat-msg ${m.role}`}>
            <div className="chat-msg-role">
              <span className="chat-msg-role-dot" />
              {m.role === "user" ? "你" : "Sentinel"}
            </div>
            <div className="chat-msg-body">{renderText(m.text)}</div>
          </div>
        ))}
        {thinking && (
          <div className="chat-msg ai">
            <div className="chat-msg-role">
              <span className="chat-msg-role-dot" />
              Sentinel
            </div>
            <div className="chat-thinking">
              <span>思考中</span>
              <span className="chat-thinking-dots">
                <span className="chat-thinking-dot" />
                <span className="chat-thinking-dot" />
                <span className="chat-thinking-dot" />
              </span>
            </div>
          </div>
        )}
      </div>

      {msgs.length <= 1 && !thinking && (
        <div className="chat-suggestions">
          {suggestions.map((s) => (
            <button key={s} className="chat-suggest" onClick={() => send(s)}>{s}</button>
          ))}
        </div>
      )}

      <div className="chat-input-wrap">
        <div className="chat-input-box">
          <textarea
            className="chat-input"
            placeholder="針對這份報告問一個問題..."
            value={input}
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault();
                send();
              }
            }}
            rows={1}
          />
          <div className="chat-input-foot">
            <div className="chat-input-hint">Enter 送出 · Shift+Enter 換行</div>
            <button className="chat-send" disabled={!input.trim()} onClick={() => send()}>
              <Icon.ArrowUp />
            </button>
          </div>
        </div>
      </div>
    </section>
  );
}

function ReportView({ report, onRescan }) {
  const [filter, setFilter] = useStateR("all");
  const [exportOpen, setExportOpen] = useStateR(false);

  const counts = useMemo(() => {
    const c = { critical: 0, high: 0, medium: 0, low: 0 };
    for (const f of report.findings) c[f.severity]++;
    return c;
  }, [report.id]);

  const totalChecks = 147;
  const elapsed = "9.2s";

  const download = (filename, content, mime) => {
    const blob = new Blob([content], { type: mime });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    setTimeout(() => { URL.revokeObjectURL(url); a.remove(); }, 100);
  };

  const baseName = `sentinel-report-${report.id}`;

  const exportTxt = () => {
    const L = window.SENTINEL.SEVERITY_LABELS;
    const lines = [];
    lines.push("═══════════════════════════════════════════════════════════");
    lines.push("  SENTINEL — 安全審計報告");
    lines.push("═══════════════════════════════════════════════════════════");
    lines.push("");
    lines.push(`日期：       ${window.SENTINEL.formatDate(report.date)}`);
    lines.push(`平台：       Arch Linux · kernel 6.8.1`);
    lines.push(`掃描深度：   ${report.depth}`);
    lines.push(`花費時間：   ${elapsed} · 檢查 ${totalChecks} 項`);
    if (report.prompt) lines.push(`提示詞：     「${report.prompt}」`);
    lines.push("");
    lines.push(`安全評分：   ${report.score} / 100  (${window.SENTINEL.scoreLabel(report.score)})`);
    lines.push("");
    lines.push(`發現數：     嚴重 ${counts.critical}  ·  高危 ${counts.high}  ·  中等 ${counts.medium}  ·  低 ${counts.low}`);
    lines.push("");
    lines.push("───────────────────────────────────────────────────────────");
    lines.push("  AI 摘要");
    lines.push("───────────────────────────────────────────────────────────");
    lines.push(report.summary);
    lines.push("");
    lines.push("───────────────────────────────────────────────────────────");
    lines.push("  發現項目");
    lines.push("───────────────────────────────────────────────────────────");
    ["critical", "high", "medium", "low"].forEach((sev) => {
      const items = report.findings.filter((f) => f.severity === sev);
      if (items.length === 0) return;
      lines.push("");
      lines.push(`── [${L[sev]}] (${items.length}) ──`);
      items.forEach((f, i) => {
        lines.push("");
        lines.push(`${i + 1}. [${L[f.severity].toUpperCase()}] ${f.title}`);
        lines.push(`   ID:          ${f.id}`);
        lines.push(`   類別:        ${window.SENTINEL.CATEGORY_LABELS[f.category] || f.category}`);
        lines.push(`   信心度:      ${f.confidence}`);
        lines.push("");
        lines.push(`   描述：`);
        lines.push(`     ${f.description}`);
        lines.push("");
        lines.push(`   位置:        ${f.evidence.location}`);
        lines.push(`   檢查指令:    $ ${f.evidence.sourceCommand}`);
        lines.push(`   觀測值:      ${f.evidence.observed}`);
        lines.push(`   預期值:      ${f.evidence.expected}`);
        lines.push(`   參考:        ${f.references.join(", ")}`);
        lines.push("");
        lines.push(`   修復建議：`);
        f.recommendation.split("\n").forEach((ln) => lines.push(`     ${ln}`));
      });
    });
    lines.push("");
    lines.push("═══════════════════════════════════════════════════════════");
    lines.push(`  報告結束 · 由 Sentinel 生成 · ${new Date().toISOString()}`);
    lines.push("═══════════════════════════════════════════════════════════");
    download(`${baseName}.txt`, lines.join("\n"), "text/plain;charset=utf-8");
    setExportOpen(false);
  };

  const exportJson = () => {
    const payload = {
      id: report.id,
      date: report.date,
      platform: "Arch Linux · kernel 6.8.1",
      depth: report.depth,
      prompt: report.prompt,
      score: report.score,
      summary: report.summary,
      stats: { ...counts, totalChecks, elapsedSeconds: 9.2 },
      findings: report.findings,
    };
    download(`${baseName}.json`, JSON.stringify(payload, null, 2), "application/json");
    setExportOpen(false);
  };

  const filtered = filter === "all"
    ? report.findings
    : report.findings.filter((f) => f.severity === filter);

  const groups = ["critical", "high", "medium", "low"]
    .map((sev) => ({ sev, items: filtered.filter((f) => f.severity === sev) }))
    .filter((g) => g.items.length > 0);

  return (
    <div className="report-layout">
      <div className="report-main">
        <div className="report-header">
          <div className="report-title-block">
            <h1>安全審計報告</h1>
            <div className="report-meta">
              <span className="report-meta-item">
                <Icon.Calendar /> {window.SENTINEL.formatDate(report.date)}
              </span>
              <span className="report-meta-item">
                <Icon.Cpu /> Arch Linux · kernel 6.8.1
              </span>
              <span className="report-meta-item">
                <Icon.Clock /> 花費 {elapsed} · 檢查 {totalChecks} 項
              </span>
            </div>
            {report.prompt && (
              <div className="report-meta" style={{ marginTop: 8 }}>
                <span className="report-meta-item" style={{ color: "var(--text-3)" }}>
                  <Icon.MessageSquare /> 提示詞：「{report.prompt}」
                </span>
              </div>
            )}
          </div>
          <div className="report-actions">
            <button className="btn btn-secondary" onClick={exportTxt}>
              <Icon.Download style={{ width: 14, height: 14, verticalAlign: -2, marginRight: 4 }} />
              匯出 TXT
            </button>
            <button className="btn btn-secondary" onClick={exportJson}>
              <Icon.Download style={{ width: 14, height: 14, verticalAlign: -2, marginRight: 4 }} />
              匯出 JSON
            </button>
            <button className="btn btn-primary" onClick={onRescan}>
              <Icon.RefreshCw style={{ width: 14, height: 14, verticalAlign: -2, marginRight: 4 }} />
              重新掃描
            </button>
          </div>
        </div>

        <div className="overview">
          <ScoreRing score={report.score} />
          <div className="sev-grid">
            <div className="sev-cell" data-sev="critical">
              <div className="sev-cell-label">嚴重</div>
              <div className="sev-cell-value">{counts.critical}</div>
            </div>
            <div className="sev-cell" data-sev="high">
              <div className="sev-cell-label">高危</div>
              <div className="sev-cell-value">{counts.high}</div>
            </div>
            <div className="sev-cell" data-sev="medium">
              <div className="sev-cell-label">中等</div>
              <div className="sev-cell-value">{counts.medium}</div>
            </div>
            <div className="sev-cell" data-sev="low">
              <div className="sev-cell-label">低風險</div>
              <div className="sev-cell-value">{counts.low}</div>
            </div>
          </div>
        </div>

        <div className="summary-card">
          <h3><Icon.Sparkle /> AI 摘要</h3>
          <p>{report.summary}</p>
        </div>

        <div className="findings-section-title">
          <h2>發現項目</h2>
          <div className="findings-filters">
            <button className={`filter-btn ${filter === "all" ? "active" : ""}`} onClick={() => setFilter("all")}>
              全部 <span className="filter-btn-count">{report.findings.length}</span>
            </button>
            {["critical", "high", "medium", "low"].map((s) => (
              <button key={s} className={`filter-btn ${filter === s ? "active" : ""}`} onClick={() => setFilter(s)}>
                {window.SENTINEL.SEVERITY_LABELS[s]} <span className="filter-btn-count">{counts[s]}</span>
              </button>
            ))}
          </div>
        </div>

        {groups.map((g) => (
          <div key={g.sev} className="finding-group">
            <div className="finding-group-header">
              <span className="finding-group-sev">
                <span className="finding-group-swatch" style={{ background: `var(--sev-${g.sev})` }} />
                {window.SENTINEL.SEVERITY_LABELS[g.sev]}
              </span>
              <span className="finding-group-count">{g.items.length} 項</span>
            </div>
            {g.items.map((f, i) => (
              <Finding
                key={f.id}
                finding={f}
                defaultOpen={g.sev === "critical" && i === 0}
              />
            ))}
          </div>
        ))}

        {groups.length === 0 && (
          <div style={{ padding: 48, textAlign: "center", color: "var(--text-3)" }}>
            沒有符合條件的項目
          </div>
        )}
      </div>

      <ChatPanel report={report} />
    </div>
  );
}

window.ReportView = ReportView;
