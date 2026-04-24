// Settings modal (channel manager) + History drawer + Tweaks panel
const { useState: useStateUI } = React;

const PROVIDER_LABELS = {
  anthropic: "Anthropic",
  openai: "OpenAI 相容",
  claude_code: "Claude Code SDK",
  ANTHROPIC: "Anthropic",
  OPENAI_COMPATIBLE: "OpenAI 相容",
  CLAUDE_CODE_SDK: "Claude Code SDK",
};

function normalizeProvider(p) {
  if (!p) return "openai";
  if (p === "ANTHROPIC") return "anthropic";
  if (p === "OPENAI_COMPATIBLE") return "openai";
  if (p === "CLAUDE_CODE_SDK") return "claude_code";
  return p;
}

function SettingsModal({ config, onSave, onClose, channelOps }) {
  const [scanDepth, setScanDepth] = useStateUI(config.scanDepth);
  const [tgToken, setTgToken] = useStateUI(config.telegramToken);
  const [tgChat, setTgChat] = useStateUI(config.telegramChatId);
  const [showTgToken, setShowTgToken] = useStateUI(false);
  const [editing, setEditing] = useStateUI(null); // { id: 'new' | <channel id>, draft: {...} }

  const channels = config.channels || [];
  const activeId = config.activeChannelId;

  const emptyDraft = () => ({
    name: "", provider: "openai", apiKey: "", baseUrl: "",
    model: "", contextWindow: 200000,
  });

  const startAdd = () => setEditing({ id: "new", draft: emptyDraft() });
  const startEdit = (ch) => setEditing({
    id: ch.id,
    draft: {
      name: ch.name,
      provider: normalizeProvider(ch.provider),
      apiKey: "", // never leak stored secret — blank means "keep existing"
      baseUrl: ch.baseUrl || "",
      model: ch.model || "",
      contextWindow: ch.contextWindow || 200000,
    },
  });
  const cancelEdit = () => setEditing(null);
  const updateDraft = (k, v) => setEditing((e) => (e ? { ...e, draft: { ...e.draft, [k]: v } } : e));

  const saveEdit = async () => {
    if (!editing) return;
    const d = editing.draft;
    if (!d.name.trim()) { alert("請輸入渠道名稱"); return; }
    if (!d.baseUrl.trim() || !d.model.trim()) { alert("請填寫 Base URL 與 Model"); return; }
    if (editing.id === "new" && !d.apiKey.trim()) { alert("請填寫 API Key"); return; }
    try {
      if (editing.id === "new") {
        await channelOps.add(d);
      } else {
        await channelOps.update(editing.id, d);
      }
      setEditing(null);
    } catch (e) {
      alert("儲存渠道失敗: " + (e.message || e));
    }
  };

  const delChannel = async (id) => {
    if (!confirm("確定要刪除此渠道？")) return;
    try { await channelOps.remove(id); } catch (e) { alert("刪除失敗: " + (e.message || e)); }
  };

  const activate = async (id) => {
    try { await channelOps.setActive(id); } catch (e) { alert("啟用失敗: " + (e.message || e)); }
  };

  const saveAndClose = () => {
    onSave({ ...config, scanDepth, telegramToken: tgToken, telegramChatId: tgChat });
    onClose();
  };

  const sectionHeader = (text, icon = null) => (
    <div style={{
      fontSize: "var(--size-xs)", color: "var(--text-3)",
      textTransform: "uppercase", letterSpacing: "0.06em",
      fontWeight: 600, marginBottom: 12,
      display: "flex", alignItems: "center", gap: 6,
    }}>
      {icon}
      {text}
    </div>
  );

  return (
    <div className="modal-wrap">
      <div className="scrim" onClick={onClose} />
      <div className="modal" role="dialog" aria-label="設定">
        <div className="modal-header">
          <h2 className="modal-title">設定</h2>
          <button className="icon-btn" onClick={onClose} aria-label="關閉">
            <Icon.X />
          </button>
        </div>

        <div className="modal-body">
          {/* ==== LLM 渠道 ==== */}
          <div style={{ marginBottom: 24 }}>
            {sectionHeader("LLM 渠道")}

            {channels.length === 0 && !editing && (
              <div style={{
                padding: "16px", textAlign: "center",
                color: "var(--text-3)", fontSize: "var(--size-sm)",
                border: "1px dashed var(--border)", borderRadius: "var(--r-md)", marginBottom: 12,
              }}>
                尚未新增任何渠道。點擊下方「＋ 新增渠道」開始設定。
              </div>
            )}

            {channels.map((ch) => {
              const isActive = ch.id === activeId;
              const hasKey = ch.apiKeySet ?? !!ch.apiKey;
              return (
                <div key={ch.id} style={{
                  display: "flex", alignItems: "center", gap: 10,
                  padding: "10px 12px",
                  border: "1px solid " + (isActive ? "var(--accent)" : "var(--border)"),
                  borderRadius: "var(--r-md)", marginBottom: 8,
                  background: isActive ? "var(--surface)" : "transparent",
                }}>
                  <input
                    type="radio" checked={isActive}
                    onChange={() => activate(ch.id)}
                    aria-label={`啟用 ${ch.name}`}
                    style={{ accentColor: "var(--accent)", cursor: "pointer" }}
                  />
                  <div style={{ flex: 1, minWidth: 0 }}>
                    <div style={{ fontWeight: 500, fontSize: "var(--size-sm)" }}>{ch.name}</div>
                    <div style={{
                      fontSize: "var(--size-xs)", color: "var(--text-3)",
                      fontFamily: "var(--mono)",
                      overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap",
                    }}>
                      {PROVIDER_LABELS[ch.provider] || ch.provider} · {ch.model || "(無 model)"}
                      {!hasKey && " · ⚠ 未設 API Key"}
                    </div>
                  </div>
                  <button className="btn btn-ghost" style={{ padding: "4px 10px", fontSize: "var(--size-xs)" }}
                    onClick={() => startEdit(ch)}>編輯</button>
                  <button className="btn btn-ghost" style={{ padding: "4px 10px", fontSize: "var(--size-xs)", color: "var(--sev-high)" }}
                    onClick={() => delChannel(ch.id)}>刪除</button>
                </div>
              );
            })}

            {editing && (
              <div style={{
                padding: 14,
                border: "1px solid var(--accent)", borderRadius: "var(--r-md)",
                marginBottom: 12, marginTop: channels.length > 0 ? 8 : 0,
              }}>
                <div style={{ fontSize: "var(--size-xs)", color: "var(--text-2)", marginBottom: 10, fontWeight: 600 }}>
                  {editing.id === "new" ? "新增渠道" : "編輯渠道"}
                </div>

                <div className="field">
                  <label className="field-label">渠道名稱</label>
                  <input className="field-input" placeholder="例如: Claude Sonnet 正式"
                    value={editing.draft.name} onChange={(e) => updateDraft("name", e.target.value)} />
                </div>

                <div className="field">
                  <label className="field-label">Provider</label>
                  <div className="seg">
                    {[
                      { k: "anthropic", l: "Anthropic" },
                      { k: "openai", l: "OpenAI 相容" },
                      { k: "claude_code", l: "Claude Code SDK" },
                    ].map((p) => (
                      <button key={p.k}
                        className={`seg-option ${editing.draft.provider === p.k ? "active" : ""}`}
                        onClick={() => updateDraft("provider", p.k)}>{p.l}</button>
                    ))}
                  </div>
                </div>

                <div className="field">
                  <label className="field-label">
                    API Key
                    {editing.id !== "new" && (
                      <span style={{ color: "var(--text-3)", fontWeight: 400, marginLeft: 6 }}>
                        （留空則保留原本的 Key）
                      </span>
                    )}
                  </label>
                  <input type="password" className="field-input mono"
                    placeholder={editing.id === "new" ? "sk-ant-... 或 sk-..." : "留空保留原值"}
                    value={editing.draft.apiKey}
                    onChange={(e) => updateDraft("apiKey", e.target.value)} />
                </div>

                <div className="field">
                  <label className="field-label">API Base URL</label>
                  <input className="field-input mono"
                    placeholder="https://api.anthropic.com/v1 / https://api.openai.com/v1 / http://localhost:8317"
                    value={editing.draft.baseUrl}
                    onChange={(e) => updateDraft("baseUrl", e.target.value)} />
                </div>

                <div className="field">
                  <label className="field-label">Model</label>
                  <input className="field-input mono"
                    placeholder="claude-sonnet-4-20250514 / gpt-4o / gemini-3-flash-preview"
                    value={editing.draft.model}
                    onChange={(e) => updateDraft("model", e.target.value)} />
                </div>

                <div className="field">
                  <label className="field-label">Context Window</label>
                  <input type="number" className="field-input mono"
                    value={editing.draft.contextWindow}
                    onChange={(e) => updateDraft("contextWindow", Number(e.target.value))} />
                </div>

                <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 4 }}>
                  <button className="btn btn-ghost" onClick={cancelEdit}>取消</button>
                  <button className="btn btn-primary" onClick={saveEdit}>
                    {editing.id === "new" ? "新增" : "儲存變更"}
                  </button>
                </div>
              </div>
            )}

            {!editing && (
              <button className="btn btn-ghost" onClick={startAdd}
                style={{ width: "100%", border: "1px dashed var(--border)", padding: 10 }}>
                ＋ 新增渠道
              </button>
            )}
          </div>

          {/* ==== 掃描行為 ==== */}
          <div style={{ marginBottom: 24 }}>
            {sectionHeader("掃描行為")}
            <div className="field">
              <label className="field-label">預設掃描深度</label>
              <div className="seg">
                {[
                  { k: "fast", label: "快速", sub: "~2 分鐘" },
                  { k: "standard", label: "標準", sub: "~5 分鐘" },
                  { k: "deep", label: "深度", sub: "~15 分鐘" },
                ].map((d) => (
                  <button key={d.k}
                    className={`seg-option ${scanDepth === d.k ? "active" : ""}`}
                    onClick={() => setScanDepth(d.k)}>
                    {d.label}
                    <div style={{ color: "var(--text-3)", fontSize: 10, fontWeight: 400, marginTop: 2 }}>{d.sub}</div>
                  </button>
                ))}
              </div>
            </div>
          </div>

          {/* ==== Telegram 通知 ==== */}
          <div>
            {sectionHeader("Telegram 通知", <Icon.Send style={{ width: 12, height: 12 }} />)}
            <div className="field">
              <label className="field-label">Bot Token</label>
              <div className="input-pw-wrap">
                <input type={showTgToken ? "text" : "password"} className="field-input mono"
                  placeholder="123456789:ABCdefGHI..."
                  value={tgToken} onChange={(e) => setTgToken(e.target.value)} />
                <button className="input-pw-toggle" onClick={() => setShowTgToken(!showTgToken)}
                  aria-label={showTgToken ? "隱藏" : "顯示"}>
                  {showTgToken ? <Icon.EyeOff /> : <Icon.Eye />}
                </button>
              </div>
            </div>
            <div className="field">
              <label className="field-label">Chat ID</label>
              <input className="field-input mono" placeholder="-1001234567890 或 123456789"
                value={tgChat} onChange={(e) => setTgChat(e.target.value)} />
              <div className="field-help">
                發訊息給 bot 後，查看 <code style={{ fontFamily: "var(--mono)", fontSize: "var(--size-xs)" }}>getUpdates</code> API 即可取得。
              </div>
            </div>
          </div>
        </div>

        <div className="modal-footer">
          <button className="btn btn-ghost" onClick={onClose}>取消</button>
          <button className="btn btn-primary" onClick={saveAndClose}>儲存設定</button>
        </div>
      </div>
    </div>
  );
}

function HistoryDrawer({ open, onClose, history, activeId, onSelect, onClear }) {
  const groups = window.SENTINEL.groupHistoryByDate(history);

  return (
    <React.Fragment>
      {open && <div className="scrim" onClick={onClose} />}
      <aside className={`drawer ${open ? "open" : ""}`} aria-label="掃描歷史" aria-hidden={!open}>
        <div className="drawer-header">
          <div>
            <h2 className="drawer-title">掃描歷史</h2>
            <div className="drawer-sub">{history.length} 份報告</div>
          </div>
          <div style={{ display: "flex", gap: 2 }}>
            {history.length > 0 && (
              <button className="icon-btn" onClick={onClear} aria-label="清除全部" title="清除全部">
                <Icon.Trash />
              </button>
            )}
            <button className="icon-btn" onClick={onClose} aria-label="關閉">
              <Icon.X />
            </button>
          </div>
        </div>

        <div className="drawer-body">
          {history.length === 0 && (
            <div className="drawer-empty">
              <Icon.History style={{ width: 24, height: 24, opacity: 0.5, marginBottom: 10 }} />
              <div>尚無掃描記錄</div>
              <div style={{ fontSize: "var(--size-xs)", marginTop: 6 }}>執行第一次掃描以開始</div>
            </div>
          )}

          {groups.map(([label, items]) => (
            <div key={label} className="history-group">
              <div className="history-group-label">{label}</div>
              {items.map((h) => (
                <button
                  key={h.id}
                  className={`history-item ${activeId === h.id ? "active" : ""}`}
                  onClick={() => onSelect(h.id)}
                >
                  <div
                    className="history-score"
                    data-level={window.SENTINEL.scoreLevel(h.score)}
                  >
                    {h.score}
                  </div>
                  <div className="history-meta">
                    <div className="history-prompt">{h.prompt || "完整系統安全審計"}</div>
                    <div className="history-date">
                      <span>{window.SENTINEL.formatDate(h.date)}</span>
                      <span className="history-dot">·</span>
                      <span>{h.findings.length} 項</span>
                    </div>
                  </div>
                </button>
              ))}
            </div>
          ))}
        </div>
      </aside>
    </React.Fragment>
  );
}

function TweaksPanel({ theme, setTheme, fontScale, setFontScale, onClose }) {
  return (
    <div className="tweaks">
      <div className="tweaks-header">
        <span>Tweaks</span>
        <button className="icon-btn" style={{ width: 22, height: 22 }} onClick={onClose} aria-label="關閉">
          <Icon.X style={{ width: 12, height: 12 }} />
        </button>
      </div>
      <div className="tweaks-body">
        <div>
          <div className="tweak-label"><span>主題</span></div>
          <div className="seg">
            <button className={`seg-option ${theme === "dark" ? "active" : ""}`} onClick={() => setTheme("dark")}>
              <Icon.Moon style={{ width: 12, height: 12, verticalAlign: -2, marginRight: 4 }} /> 深色
            </button>
            <button className={`seg-option ${theme === "light" ? "active" : ""}`} onClick={() => setTheme("light")}>
              <Icon.Sun style={{ width: 12, height: 12, verticalAlign: -2, marginRight: 4 }} /> 淺色
            </button>
          </div>
        </div>
        <div>
          <div className="tweak-label">
            <span>字體大小</span>
            <span className="tweak-label-value">{Math.round(fontScale * 100)}%</span>
          </div>
          <input
            type="range"
            min="0.85"
            max="1.2"
            step="0.05"
            value={fontScale}
            onChange={(e) => setFontScale(Number(e.target.value))}
            style={{ width: "100%", accentColor: "var(--accent)" }}
          />
        </div>
      </div>
    </div>
  );
}

window.SettingsModal = SettingsModal;
window.HistoryDrawer = HistoryDrawer;
window.TweaksPanel = TweaksPanel;
