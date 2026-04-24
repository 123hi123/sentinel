// Main app — connects to Rust backend via GraphQL + REST polling
const { useState: useStateA, useEffect: useEffectA } = React;

const LS_KEYS = {
  config: "sentinel.config",
  theme: "sentinel.theme",
  fontScale: "sentinel.fontScale",
  tweaksOpen: "sentinel.tweaksOpen",
  currentView: "sentinel.currentView",
  currentReportId: "sentinel.currentReportId",
};

function loadLS(key, fallback) {
  try {
    const v = localStorage.getItem(key);
    return v == null ? fallback : JSON.parse(v);
  } catch { return fallback; }
}
function saveLS(key, v) {
  try { localStorage.setItem(key, JSON.stringify(v)); } catch {}
}

const DEFAULT_CONFIG = {
  channels: [],
  activeChannelId: null,
  scanDepth: "standard",
  telegramToken: "",
  telegramChatId: "",
  schedule: {
    enabled: false,
    everyDays: 7,
    time: "09:00",
    depth: "standard",
    prompt: "",
    tz: "Asia/Taipei",
    nextRun: null,
  },
};

// Migrate legacy single-channel localStorage to new channels schema.
function migrateConfig(raw) {
  if (!raw || typeof raw !== "object") return { ...DEFAULT_CONFIG };
  if (Array.isArray(raw.channels)) {
    return { ...DEFAULT_CONFIG, ...raw };
  }
  const merged = { ...DEFAULT_CONFIG, ...raw, channels: [], activeChannelId: null };
  const modelName = raw.model === "custom" ? (raw.customModel || "") : (raw.model || "");
  if ((raw.apiKey && raw.apiKey.length > 0) || (raw.baseUrl && raw.baseUrl.length > 0)) {
    const id = (typeof crypto !== "undefined" && crypto.randomUUID) ? crypto.randomUUID() : `ch-${Date.now()}`;
    const providerLabel = ({
      anthropic: "Anthropic",
      openai: "OpenAI 相容",
      claude_code: "Claude Code SDK",
    })[raw.provider] || "OpenAI 相容";
    merged.channels = [{
      id,
      name: `${providerLabel} · ${modelName || "未命名"}`,
      provider: raw.provider || "openai",
      apiKey: raw.apiKey || "",
      baseUrl: raw.baseUrl || "",
      model: modelName,
      contextWindow: raw.contextWindow || 200000,
    }];
    merged.activeChannelId = id;
  }
  delete merged.provider; delete merged.apiKey; delete merged.baseUrl;
  delete merged.model; delete merged.customModel; delete merged.contextWindow;
  return merged;
}

function findActiveChannel(config) {
  if (!config || !Array.isArray(config.channels)) return null;
  return config.channels.find(c => c.id === config.activeChannelId) || null;
}

function App() {
  const [view, setView] = useStateA(() => loadLS(LS_KEYS.currentView, "home"));
  const [theme, setThemeRaw] = useStateA(() => loadLS(LS_KEYS.theme, "dark"));
  const [fontScale, setFontScaleRaw] = useStateA(() => loadLS(LS_KEYS.fontScale, 1));
  const [config, setConfig] = useStateA(() => migrateConfig(loadLS(LS_KEYS.config, {})));
  const [settingsOpen, setSettingsOpen] = useStateA(false);
  const [historyOpen, setHistoryOpen] = useStateA(false);
  const [tweaksOpen, setTweaksOpen] = useStateA(() => loadLS(LS_KEYS.tweaksOpen, false));

  const [history, setHistory] = useStateA(() => loadLS("sentinel.history", []));
  const [currentReportId, setCurrentReportId] = useStateA(() => loadLS(LS_KEYS.currentReportId, null));
  const [pendingScan, setPendingScan] = useStateA(null);

  useEffectA(() => {
    if (view === "report" && !currentReportId) setView("home");
    if (view === "scanning" && !pendingScan) setView("home");
  }, []);

  // Persist
  useEffectA(() => { saveLS(LS_KEYS.theme, theme); document.documentElement.setAttribute("data-theme", theme); }, [theme]);
  useEffectA(() => { saveLS(LS_KEYS.fontScale, fontScale); document.documentElement.style.setProperty("--font-scale", fontScale); }, [fontScale]);
  useEffectA(() => saveLS(LS_KEYS.config, config), [config]);
  useEffectA(() => saveLS(LS_KEYS.currentView, view), [view]);
  useEffectA(() => saveLS(LS_KEYS.currentReportId, currentReportId), [currentReportId]);
  useEffectA(() => saveLS(LS_KEYS.tweaksOpen, tweaksOpen), [tweaksOpen]);
  useEffectA(() => saveLS("sentinel.history", history), [history]);

  // On first load: pull authoritative channel list from backend (it's the source
  // of truth — localStorage may be stale or cleared), then push non-channel
  // fields (scan depth, telegram) back.
  useEffectA(() => {
    if (!window.SentinelAPI) return;
    (async () => {
      try {
        const bc = await window.SentinelAPI.getConfig();
        if (bc && Array.isArray(bc.channels)) {
          setConfig((prev) => ({
            ...prev,
            channels: bc.channels.map((ch) => ({
              id: ch.id,
              name: ch.name,
              provider: (({
                ANTHROPIC: "anthropic", OPENAI_COMPATIBLE: "openai", CLAUDE_CODE_SDK: "claude_code",
              })[ch.provider] || ch.provider),
              apiKey: "", // backend never returns the secret; empty means "untouched"
              apiKeySet: !!ch.apiKeySet,
              baseUrl: ch.baseUrl || "",
              model: ch.model || "",
              contextWindow: ch.contextWindow || 200000,
            })),
            activeChannelId: bc.activeChannelId || null,
          }));
        }
      } catch (e) { console.warn("getConfig failed:", e); }
      window.SentinelAPI.updateConfig({
        scanDepth: config.scanDepth,
        telegramToken: config.telegramToken,
        telegramChatId: config.telegramChatId,
      }).catch(() => {});
    })();
  }, []);

  const activeChannel = findActiveChannel(config);
  // `apiKey` is a local draft (backend never returns the secret); `apiKeySet`
  // is the authoritative flag from the backend — treat either as "has key".
  const hasApiKey = !!(
    activeChannel &&
    (activeChannel.apiKeySet || activeChannel.apiKey) &&
    activeChannel.baseUrl
  );

  const setTheme = (t) => setThemeRaw(t);
  const setFontScale = (f) => setFontScaleRaw(f);

  const startScan = async (prompt, depth) => {
    // Sync non-channel config (scan depth) to backend first.
    // Channels are synced independently via CRUD.
    try {
      await window.SentinelAPI.updateConfig({
        scanDepth: depth,
        telegramToken: config.telegramToken,
        telegramChatId: config.telegramChatId,
      });
    } catch (e) {
      console.warn("Failed to sync config:", e);
    }

    // Start scan via API
    try {
      const result = await window.SentinelAPI.startScan(depth, prompt);
      if (!result.success) {
        alert(result.error || "掃描啟動失敗");
        return;
      }
      setPendingScan({ prompt, depth, scanId: result.scanId });
      setView("scanning");
    } catch (e) {
      alert("無法連接後端: " + e.message);
    }
  };

  const completeScan = async (prompt, depth) => {
    // Fetch real report from backend
    try {
      const report = await window.SentinelAPI.getReport();
      if (report) {
        const newReport = {
          id: report.scanId || `r-${Date.now()}`,
          prompt: prompt || "完整系統安全審計",
          date: new Date(report.scanDate || Date.now()),
          score: report.score,
          depth,
          findings: report.findings.map(f => ({
            ...f,
            evidence: {
              sourceCommand: f.evidence.sourceCommand,
              observed: f.evidence.observed,
              expected: f.evidence.expected,
              location: f.evidence.location || "",
            },
          })),
          summary: report.summary,
        };
        setHistory((h) => [newReport, ...h]);
        setCurrentReportId(newReport.id);
        setView("report");
        setPendingScan(null);
        return;
      }
    } catch (e) {
      console.warn("Failed to fetch report:", e);
    }

    // Fallback: use scan status findings
    try {
      const status = await window.SentinelAPI.getScanStatus();
      const newReport = {
        id: `r-${Date.now()}`,
        prompt: prompt || "完整系統安全審計",
        date: new Date(),
        score: Math.max(0, 100 - (status.findings || []).reduce((acc, f) => {
          const w = { critical: 20, high: 12, medium: 6, low: 3 };
          return acc + (w[f.severity] || 1);
        }, 0)),
        depth,
        findings: status.findings || [],
        summary: `掃描完成，共發現 ${(status.findings || []).length} 項問題。`,
      };
      setHistory((h) => [newReport, ...h]);
      setCurrentReportId(newReport.id);
    } catch (e) {
      console.warn("Fallback report also failed:", e);
    }
    setView("report");
    setPendingScan(null);
  };

  const cancelScan = async () => {
    try {
      await window.SentinelAPI.stopScan();
    } catch {}
    setPendingScan(null);
    setView("home");
  };

  const selectReport = (id) => {
    setCurrentReportId(id);
    setView("report");
    setHistoryOpen(false);
  };

  const goHome = () => {
    setView("home");
    setCurrentReportId(null);
  };

  const clearHistory = () => {
    if (confirm("確定要清除所有掃描歷史嗎？此操作無法復原。")) {
      setHistory([]);
      setCurrentReportId(null);
      if (view === "report") setView("home");
    }
  };

  // Saved from SettingsModal — only non-channel fields. Channels are synced
  // via addChannel/updateChannel/deleteChannel/setActiveChannel called
  // directly by SettingsModal.
  const saveConfigAndSync = async (newConfig) => {
    setConfig(newConfig);
    try {
      await window.SentinelAPI.updateConfig({
        scanDepth: newConfig.scanDepth,
        telegramToken: newConfig.telegramToken,
        telegramChatId: newConfig.telegramChatId,
      });
    } catch (e) {
      console.warn("Failed to sync config to backend:", e);
    }
  };

  // Channel CRUD helpers — call backend then update local state.
  const channelOps = {
    add: async (chInput) => {
      const id = await window.SentinelAPI.addChannel(chInput);
      setConfig((c) => {
        const next = { ...c, channels: [...c.channels, { id, ...chInput }] };
        if (!next.activeChannelId) next.activeChannelId = id;
        return next;
      });
      return id;
    },
    update: async (id, chInput) => {
      await window.SentinelAPI.updateChannel(id, chInput);
      setConfig((c) => ({
        ...c,
        channels: c.channels.map((ch) => ch.id === id ? { ...ch, ...chInput, id } : ch),
      }));
    },
    remove: async (id) => {
      await window.SentinelAPI.deleteChannel(id);
      setConfig((c) => {
        const channels = c.channels.filter((ch) => ch.id !== id);
        const activeChannelId = c.activeChannelId === id
          ? (channels[0]?.id || null)
          : c.activeChannelId;
        return { ...c, channels, activeChannelId };
      });
    },
    setActive: async (id) => {
      await window.SentinelAPI.setActiveChannel(id);
      setConfig((c) => ({ ...c, activeChannelId: id }));
    },
  };

  const saveScheduleAndSync = async (schedData) => {
    setConfig((c) => ({ ...c, schedule: { ...c.schedule, ...schedData } }));
    try {
      await window.SentinelAPI.updateSchedule({
        enabled: schedData.enabled,
        everyDays: schedData.everyDays,
        time: schedData.time,
        depth: schedData.depth,
        prompt: schedData.prompt,
      });
    } catch (e) {
      console.warn("Failed to sync schedule:", e);
    }
  };

  const currentReport = history.find((h) => h.id === currentReportId);
  useEffectA(() => {
    if (view === "report" && !currentReport) {
      setView("home");
      setCurrentReportId(null);
    }
  }, [view, currentReport]);

  return (
    <div className="app">
      <header className="topbar">
        <button className="brand" onClick={goHome} style={{ cursor: "pointer" }}>
          <span className="brand-mark"><Icon.ShieldMark /></span>
          <span>Sentinel</span>
        </button>
        <div className="topbar-actions">
          <button
            className={`icon-btn ${historyOpen ? "active" : ""}`}
            onClick={() => setHistoryOpen(!historyOpen)}
            aria-label="歷史"
            title="掃描歷史"
          >
            <Icon.History />
          </button>
          <button
            className="icon-btn"
            onClick={() => setSettingsOpen(true)}
            aria-label="設定"
            title="設定"
          >
            <Icon.Settings />
          </button>
          <button
            className={`icon-btn ${tweaksOpen ? "active" : ""}`}
            onClick={() => setTweaksOpen(!tweaksOpen)}
            aria-label="Tweaks"
            title="介面調整"
          >
            <Icon.Sliders />
          </button>
        </div>
      </header>

      <main className="main">
        {view === "home" && (
          <HomeView
            onStartScan={startScan}
            hasApiKey={hasApiKey}
            defaultDepth={config.scanDepth}
            onDepthChange={(d) => setConfig((c) => ({ ...c, scanDepth: d }))}
            schedule={config.schedule}
            onSaveSchedule={saveScheduleAndSync}
          />
        )}
        {view === "scanning" && pendingScan && (
          <ScanView
            prompt={pendingScan.prompt}
            depth={pendingScan.depth}
            scanId={pendingScan.scanId}
            onComplete={completeScan}
            onCancel={cancelScan}
          />
        )}
        {view === "report" && currentReport && (
          <ReportView
            report={currentReport}
            onRescan={() => startScan(currentReport.prompt, currentReport.depth)}
          />
        )}
      </main>

      {settingsOpen && (
        <SettingsModal
          config={config}
          onSave={saveConfigAndSync}
          onClose={() => setSettingsOpen(false)}
          channelOps={channelOps}
        />
      )}

      <HistoryDrawer
        open={historyOpen}
        onClose={() => setHistoryOpen(false)}
        history={history}
        activeId={currentReportId}
        onSelect={selectReport}
        onClear={clearHistory}
      />

      {tweaksOpen && (
        <TweaksPanel
          theme={theme}
          setTheme={setTheme}
          fontScale={fontScale}
          setFontScale={setFontScale}
          onClose={() => setTweaksOpen(false)}
        />
      )}
    </div>
  );
}

const root = ReactDOM.createRoot(document.getElementById("root"));
root.render(<App />);
