// Home view — toggle between single scan & recurring schedule
const { useState: useStateH } = React;

function HomeView({
  onStartScan,
  hasApiKey,
  defaultDepth,
  onDepthChange,
  schedule,
  onSaveSchedule,
}) {
  const [mode, setMode] = useStateH("single"); // "single" | "schedule"
  const [prompt, setPrompt] = useStateH(schedule?.prompt || "");
  const [depth, setDepth] = useStateH(defaultDepth || "standard");

  // schedule state
  const [everyDays, setEveryDays] = useStateH(schedule?.everyDays || 7);
  const [time, setTime] = useStateH(schedule?.time || "09:00");
  const [enabled, setEnabled] = useStateH(schedule?.enabled || false);

  const tz = Intl.DateTimeFormat().resolvedOptions().timeZone || "Asia/Taipei";

  const start = () => {
    onStartScan(prompt.trim(), depth);
  };

  const setD = (d) => {
    setDepth(d);
    onDepthChange?.(d);
  };

  const saveSchedule = () => {
    onSaveSchedule?.({
      enabled: true,
      everyDays,
      time,
      depth,
      prompt: prompt.trim(),
      tz,
      nextRun: computeNextRun(everyDays, time),
    });
  };

  const disableSchedule = () => {
    onSaveSchedule?.({ ...schedule, enabled: false });
    setEnabled(false);
  };

  function computeNextRun(days, t) {
    const [h, m] = (t || "09:00").split(":").map(Number);
    const now = new Date();
    const next = new Date(now);
    next.setSeconds(0, 0);
    next.setHours(h, m);
    if (next <= now) next.setDate(next.getDate() + (days || 1));
    return next.toISOString();
  }

  const nextRunStr = (iso) => {
    if (!iso) return "";
    const d = new Date(iso);
    const y = d.getFullYear();
    const mo = String(d.getMonth() + 1).padStart(2, "0");
    const da = String(d.getDate()).padStart(2, "0");
    const hh = String(d.getHours()).padStart(2, "0");
    const mm = String(d.getMinutes()).padStart(2, "0");
    return `${y}-${mo}-${da} ${hh}:${mm}`;
  };

  return (
    <div className="home">
      <div className="home-eyebrow">
        <span className="home-eyebrow-dot" />
        {mode === "single" ? "系統已就緒 · 唯讀掃描" : "定期任務 · 交給 Sentinel 自動執行"}
      </div>

      <h1 className="home-title">
        {mode === "single" ? "今天想檢查什麼？" : "設定定期審計任務"}
      </h1>
      <p className="home-sub">
        {mode === "single"
          ? "留空可進行完整系統安全審計；或輸入自訂提示詞，讓 Sentinel 針對特定方向分析。"
          : `每隔固定天數自動掃描，完成後透過 Telegram 推送報告。時區：${tz}`}
      </p>

      {/* Mode toggle */}
      <div style={{
        display: "inline-flex",
        padding: 3,
        background: "var(--surface)",
        border: "1px solid var(--border)",
        borderRadius: "var(--r-md)",
        marginBottom: 20,
        gap: 2,
      }}>
        <button
          className={`seg-option ${mode === "single" ? "active" : ""}`}
          style={{ padding: "7px 16px" }}
          onClick={() => setMode("single")}
        >
          <Icon.Zap style={{ width: 12, height: 12, verticalAlign: -2, marginRight: 6 }} />
          單次掃描
        </button>
        <button
          className={`seg-option ${mode === "schedule" ? "active" : ""}`}
          style={{ padding: "7px 16px" }}
          onClick={() => setMode("schedule")}
        >
          <Icon.Clock style={{ width: 12, height: 12, verticalAlign: -2, marginRight: 6 }} />
          定期任務
        </button>
      </div>

      <div className="prompt-card">
        <textarea
          className="prompt-input"
          placeholder={
            mode === "single"
              ? "例如：重點看 SSH 與防火牆設定，並列出所有可疑的 SUID 執行檔..."
              : "（選填）給定期任務一個方向，例如：每次都重點檢查 SSH 與 CVE..."
          }
          value={prompt}
          onChange={(e) => setPrompt(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && mode === "single") {
              e.preventDefault();
              start();
            }
          }}
          rows={3}
        />
        <div className="prompt-footer">
          <div className="prompt-meta">
            <span className="prompt-meta-chip">
              <Icon.Cpu />
              Arch Linux
            </span>
            <span>
              {prompt.length > 0
                ? `${prompt.length} 字`
                : mode === "single" ? "留空執行完整審計" : "留空執行完整審計"}
            </span>
          </div>
          {mode === "single" ? (
            <button
              className="scan-btn"
              onClick={start}
              disabled={!hasApiKey}
              title={!hasApiKey ? "請先在設定中配置 LLM API Key" : "開始掃描 (⌘ + Enter)"}
            >
              <Icon.Shield />
              <span>開始掃描</span>
            </button>
          ) : (
            <button
              className="scan-btn"
              onClick={saveSchedule}
              disabled={!hasApiKey}
            >
              <Icon.Bell />
              <span>{schedule?.enabled ? "更新排程" : "啟用定期任務"}</span>
            </button>
          )}
        </div>
      </div>

      {mode === "single" && (
        <div className="chips">
          {window.SENTINEL.PROMPT_CHIPS.map((c) => {
            const I = Icon[c.icon] || Icon.Shield;
            return (
              <button key={c.label} className="chip" onClick={() => setPrompt(c.label)}>
                <I />
                <span>{c.label}</span>
              </button>
            );
          })}
        </div>
      )}

      {/* Depth always present */}
      <div className="home-depth" role="radiogroup" aria-label="掃描深度">
        {[
          { k: "fast", label: "快速", sub: "~2 分鐘" },
          { k: "standard", label: "標準", sub: "~5 分鐘" },
          { k: "deep", label: "深度", sub: "~15 分鐘" },
        ].map((d) => (
          <button
            key={d.k}
            className={`depth-option ${depth === d.k ? "active" : ""}`}
            onClick={() => setD(d.k)}
            role="radio"
            aria-checked={depth === d.k}
          >
            {d.label} <span style={{ color: "var(--text-3)", marginLeft: 4 }}>{d.sub}</span>
          </button>
        ))}
      </div>

      {/* Schedule-specific controls */}
      {mode === "schedule" && (
        <div style={{
          marginTop: 24,
          width: "100%",
          maxWidth: 720,
          padding: 20,
          background: "var(--surface)",
          border: "1px solid var(--border)",
          borderRadius: "var(--r-lg)",
          display: "grid",
          gridTemplateColumns: "1fr 1fr",
          gap: 20,
        }}>
          <div>
            <label className="field-label">每幾天執行一次</label>
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <input
                type="number"
                min="1"
                max="365"
                className="field-input mono"
                value={everyDays}
                onChange={(e) => setEveryDays(Math.min(365, Math.max(1, Number(e.target.value) || 1)))}
                style={{ width: 80, textAlign: "center" }}
              />
              <span style={{ color: "var(--text-2)", fontSize: "var(--size-sm)" }}>天</span>
            </div>
            <div className="field-help">例如填 7 代表每週執行，填 10 代表每 10 天一次</div>
          </div>

          <div>
            <label className="field-label">執行時間</label>
            <input
              type="time"
              className="field-input mono"
              value={time}
              onChange={(e) => setTime(e.target.value)}
            />
            <div className="field-help">依你的本地時區（{tz}）</div>
          </div>

          <div style={{ gridColumn: "1 / -1", display: "flex", justifyContent: "space-between", alignItems: "center", paddingTop: 4, borderTop: "1px solid var(--border)" }}>
            <div style={{ fontSize: "var(--size-xs)", color: "var(--text-2)" }}>
              <div style={{ color: "var(--text-3)", textTransform: "uppercase", letterSpacing: "0.04em", marginBottom: 2 }}>下次執行</div>
              <div style={{ fontFamily: "var(--mono)", color: "var(--text)" }}>
                {nextRunStr(computeNextRun(everyDays, time))}
              </div>
            </div>
            {schedule?.enabled && (
              <button className="btn btn-ghost" onClick={disableSchedule}>停用排程</button>
            )}
          </div>
        </div>
      )}

      <div className="home-footer">
        {!hasApiKey ? (
          <>
            <Icon.AlertTriangle style={{ width: 14, height: 14, color: "var(--sev-medium)", verticalAlign: -2 }} />
            <span>請先在 <kbd>設定</kbd> 中配置 LLM API Key</span>
          </>
        ) : mode === "single" ? (
          <>
            <span>唯讀模式，不會修改任何系統設定</span>
            <span className="home-footer-dot">·</span>
            <span><kbd>⌘</kbd> + <kbd>Enter</kbd> 快速掃描</span>
          </>
        ) : (
          <>
            <Icon.Send style={{ width: 12, height: 12, color: "var(--text-3)", verticalAlign: -2 }} />
            <span>掃描完成後會自動透過 Telegram 推送報告摘要</span>
          </>
        )}
      </div>

      {mode === "single" && schedule?.enabled && (
        <div style={{
          marginTop: 16,
          display: "inline-flex",
          alignItems: "center",
          gap: 8,
          padding: "6px 12px",
          background: "var(--surface)",
          border: "1px solid var(--border)",
          borderRadius: 999,
          fontSize: "var(--size-xs)",
          color: "var(--text-2)",
        }}>
          <Icon.Bell style={{ width: 12, height: 12, color: "var(--accent)" }} />
          <span>
            已排程每 {schedule.everyDays} 天於 {schedule.time} 自動審計
            {schedule.nextRun && ` · 下次：${nextRunStr(schedule.nextRun)}`}
          </span>
        </div>
      )}
    </div>
  );
}

window.HomeView = HomeView;
