// Scan in-progress view: polls backend for real-time updates
const { useEffect, useRef, useState } = React;

const PHASES = [
  { key: "recon", label: "識別" },
  { key: "exposure", label: "暴露面" },
  { key: "identity", label: "身份" },
  { key: "integrity", label: "完整性" },
  { key: "vuln", label: "漏洞" },
  { key: "behavior", label: "行為" },
  { key: "report", label: "報告" },
];

function pad2(n) { return String(n).padStart(2, "0"); }
function nowStamp(elapsedMs) {
  const s = Math.floor(elapsedMs / 1000);
  return `${pad2(Math.floor(s / 60))}:${pad2(s % 60)}`;
}

function ScanView({ prompt, depth, scanId, onComplete, onCancel }) {
  const [elapsed, setElapsed] = useState(0);
  const [activePhase, setActivePhase] = useState(0);
  const [donePhases, setDonePhases] = useState([]);
  const [logs, setLogs] = useState([{ stamp: "00:00", sev: "info", text: "啟動 Sentinel 安全審計引擎..." }]);
  const [findings, setFindings] = useState([]);
  const [completed, setCompleted] = useState(false);
  const [scanError, setScanError] = useState(null);
  const logScrollRef = useRef(null);
  const startRef = useRef(Date.now());
  const lastUpdateCount = useRef(0);

  useEffect(() => {
    const tick = setInterval(() => {
      setElapsed(Date.now() - startRef.current);
    }, 500);
    return () => clearInterval(tick);
  }, []);

  useEffect(() => {
    if (completed) return;
    const poll = setInterval(async () => {
      try {
        const updates = await window.SentinelAPI.getUpdates();
        if (!updates || updates.length === 0) return;
        const newUpdates = updates.slice(lastUpdateCount.current);
        lastUpdateCount.current = updates.length;

        for (const u of newUpdates) {
          const stamp = nowStamp(Date.now() - startRef.current);

          if (u.type === "PHASE_CHANGE" && u.phase) {
            const idx = PHASES.findIndex(p => p.key === u.phase);
            if (idx >= 0) {
              setActivePhase(idx);
              setDonePhases(prev => {
                const next = [...prev];
                for (let i = 0; i < idx; i++) {
                  if (!next.includes(PHASES[i].key)) next.push(PHASES[i].key);
                }
                return next;
              });
            }
          }

          if (u.type === "LOG" && u.logMessage) {
            setLogs(prev => {
              const next = [...prev, { stamp, sev: "info", text: u.logMessage }];
              return next.length > 200 ? next.slice(-200) : next;
            });
          }

          if (u.type === "FINDING" && u.finding) {
            const f = u.finding;
            setFindings(prev => [...prev, f]);
            setLogs(prev => {
              const sev = f.severity || "info";
              const next = [...prev, { stamp, sev, text: `發現：${f.title}` }];
              return next.length > 200 ? next.slice(-200) : next;
            });
          }

          if (u.type === "COMPLETE") {
            setCompleted(true);
            setDonePhases(PHASES.map(p => p.key));
            setLogs(prev => [...prev, { stamp, sev: "info", text: "掃描完成！" }]);
            clearInterval(poll);
            setTimeout(() => onComplete(prompt, depth), 800);
            return;
          }

          if (u.type === "ERROR") {
            setLogs(prev => [...prev, { stamp, sev: "critical", text: `錯誤：${u.logMessage || "未知錯誤"}` }]);
          }
        }
      } catch (e) {}
    }, 1500);
    return () => clearInterval(poll);
  }, [completed]);

  useEffect(() => {
    if (completed) return;
    const statusPoll = setInterval(async () => {
      try {
        const status = await window.SentinelAPI.pollStatus();
        if (status.state === "Completed" && !completed) {
          setCompleted(true);
          setDonePhases(PHASES.map(p => p.key));
          clearInterval(statusPoll);
          setTimeout(() => onComplete(prompt, depth), 800);
        }
        if (status.state === "Error" && !completed) {
          setScanError(status.error || "未知錯誤（後端未回傳訊息）");
          setCompleted(true);
          clearInterval(statusPoll);
          // Do NOT navigate to a fake 100-point report — stay here so the user
          // can read the error and decide whether to retry / go back.
        }
      } catch {}
    }, 3000);
    return () => clearInterval(statusPoll);
  }, [completed]);

  useEffect(() => {
    if (logScrollRef.current) {
      logScrollRef.current.scrollTop = logScrollRef.current.scrollHeight;
    }
  }, [logs]);

  const stats = {
    critical: findings.filter(f => f.severity === "critical").length,
    high: findings.filter(f => f.severity === "high").length,
    medium: findings.filter(f => f.severity === "medium").length,
    low: findings.filter(f => f.severity === "low").length,
  };

  return (
    <div className="scan-page">
      <div className="scan-header">
        <div>
          <h2>{scanError ? "掃描失敗" : "正在掃描你的系統"}</h2>
          <div className="scan-header-sub">
            {prompt ? `「${prompt}」` : "完整系統安全審計"} · {depth === "fast" ? "快速" : depth === "deep" ? "深度" : "標準"}掃描
          </div>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
          <div className="scan-elapsed">
            <span className="scan-elapsed-pulse" />
            <span>{nowStamp(elapsed)}</span>
          </div>
          <button className="btn btn-ghost" onClick={onCancel}>{scanError ? "返回首頁" : "取消"}</button>
        </div>
      </div>

      {scanError && (
        <div style={{
          margin: "16px 0",
          padding: "14px 16px",
          background: "rgba(255, 80, 80, 0.06)",
          border: "1px solid var(--sev-critical)",
          borderRadius: "var(--r-md)",
          display: "flex",
          gap: 12,
          alignItems: "flex-start",
        }}>
          <Icon.AlertTriangle style={{ width: 18, height: 18, color: "var(--sev-critical)", flexShrink: 0, marginTop: 2 }} />
          <div style={{ flex: 1, minWidth: 0 }}>
            <div style={{ fontWeight: 600, color: "var(--sev-critical)", marginBottom: 4 }}>
              LLM API 呼叫失敗
            </div>
            <div style={{ fontFamily: "var(--mono)", fontSize: "var(--size-xs)", color: "var(--text-2)", wordBreak: "break-all", whiteSpace: "pre-wrap" }}>
              {scanError}
            </div>
            <div style={{ marginTop: 10, fontSize: "var(--size-xs)", color: "var(--text-3)" }}>
              請檢查設定中啟用的渠道：API Key、Base URL、Model 是否正確，或嘗試切換到其他渠道後再試。
            </div>
          </div>
        </div>
      )}

      <div className="phase-row">
        {PHASES.map((p, i) => {
          const isDone = donePhases.includes(p.key);
          const isActive = i === activePhase && !completed;
          const cls = isDone ? "done" : isActive ? "active" : "";
          return (
            <div key={p.key} className={`phase ${cls}`}>
              <span className="phase-box" />
              <span>{p.label}</span>
            </div>
          );
        })}
      </div>

      <div className="scan-grid">
        <div className="log-panel">
          <div className="log-panel-header">
            <div className="log-panel-header-left">
              <span className="log-dot" />
              <span>sentinel.log</span>
            </div>
            <span>{logs.length} 行 · {completed ? "完成" : "即時"}</span>
          </div>
          <div className="log-scroll" ref={logScrollRef}>
            {logs.map((l, i) => (
              <div key={i} className="log-line">
                <span className="log-line-time">[{l.stamp}]</span>
                <span className={`log-line-sev ${l.sev}`}>
                  {l.sev === "info" ? "INFO" : l.sev.toUpperCase()}
                </span>
                <span>{l.text}</span>
              </div>
            ))}
            {!completed && (
              <div className="log-line">
                <span className="log-line-time">[{nowStamp(elapsed)}]</span>
                <span className="log-line-sev info">...</span>
                <span style={{ opacity: 0.6 }}>執行中</span>
              </div>
            )}
          </div>
        </div>

        <div className="scan-side">
          <div className="stat-card">
            <h4 className="stat-card-title">已發現</h4>
            <div className="stat-row">
              <span className="stat-label"><span className="stat-swatch" style={{ background: "var(--sev-critical)" }} />嚴重</span>
              <span className="stat-value">{stats.critical}</span>
            </div>
            <div className="stat-row">
              <span className="stat-label"><span className="stat-swatch" style={{ background: "var(--sev-high)" }} />高危</span>
              <span className="stat-value">{stats.high}</span>
            </div>
            <div className="stat-row">
              <span className="stat-label"><span className="stat-swatch" style={{ background: "var(--sev-medium)" }} />中等</span>
              <span className="stat-value">{stats.medium}</span>
            </div>
            <div className="stat-row">
              <span className="stat-label"><span className="stat-swatch" style={{ background: "var(--sev-low)" }} />低風險</span>
              <span className="stat-value">{stats.low}</span>
            </div>
          </div>

          <div className="live-findings">
            {findings.length === 0 && (
              <div style={{ padding: 18, textAlign: "center", color: "var(--text-3)", fontSize: "var(--size-xs)" }}>
                尚未發現問題
              </div>
            )}
            {findings.slice().reverse().map((f, i) => (
              <div key={f.id || i} className="live-finding" data-sev={f.severity}>
                <h4 className="live-finding-title">{f.title}</h4>
                <div className="live-finding-meta">{f.id}</div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

window.ScanView = ScanView;
