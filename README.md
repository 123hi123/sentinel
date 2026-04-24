# Sentinel

AI-powered personal computer security audit tool. Rust backend + React CDN frontend.

Sentinel runs read-only system checks, feeds the output to an LLM for analysis, and produces actionable security reports — designed for non-technical users.

## Features

- Read-only auditing — never modifies your system
- LLM-driven analysis (Anthropic Claude / OpenAI-compatible)
- 20+ security checks: open ports, SSH config, firewall, SUID files, disk encryption, kernel params, package CVEs, rootkit scanning, and more
- Real-time scan progress via SSE
- Prompt injection defense on all tool outputs
- Cross-platform: Linux, macOS, Windows (Linux most complete)
- Dark/light theme web UI
- Export reports as JSON

## Architecture

```
┌──────────────────────────────────────────────┐
│              Web Frontend (React CDN)         │
│         front/ — JSX + CSS, no build step     │
└──────────────────┬───────────────────────────┘
                   │ GraphQL POST /graphql
┌──────────────────▼───────────────────────────┐
│              Rust Backend (back/)              │
│  GraphQL API · LLM Harness · Tool Executor    │
│  Agent Orchestrator (Plan→Execute→Verify)     │
└──────────────────────────────────────────────┘
```

## Prerequisites

- **Rust toolchain** (1.75+) — install via [rustup](https://rustup.rs)
- **LLM API key** — Anthropic or any OpenAI-compatible provider
- **Linux** recommended (Arch/Ubuntu/Fedora). macOS partially supported. Windows experimental.

## Quick Start

### 1. Clone

```bash
git clone https://github.com/123hi123/sentinel.git
cd sentinel
```

### 2. Set environment variable

```bash
export ANTHROPIC_API_KEY="your-api-key-here"
```

Or configure via the web UI settings panel after launching.

### 3. Run

```bash
./run.sh
```

This compiles and starts the server. Open **http://127.0.0.1:3000** in your browser.

### 4. Use

1. Click the gear icon (top-right) to open Settings
2. Select your LLM provider and enter your API key
3. Choose scan depth: Quick (~2 min) / Standard (~5 min) / Deep (~15 min)
4. Click **Start Security Scan**
5. Watch findings appear in real-time
6. Review the report and export if needed

## Deploy as systemd Service (Linux)

For a persistent deployment that survives reboots:

```bash
# 1. Create the service file
mkdir -p ~/.config/systemd/user

cat > ~/.config/systemd/user/sentinel.service << 'EOF'
[Unit]
Description=Sentinel Security Audit Tool
After=network.target

[Service]
Type=simple
WorkingDirectory=/path/to/sentinel/back
ExecStart=/path/to/sentinel/run.sh
Restart=on-failure
RestartSec=5
Environment=ANTHROPIC_API_KEY=your-api-key-here

[Install]
WantedBy=default.target
EOF

# 2. Edit the paths and API key in the service file
# Replace /path/to/sentinel with your actual path

# 3. Enable and start
systemctl --user daemon-reload
systemctl --user enable sentinel
systemctl --user start sentinel

# 4. Enable linger so it runs even when you're logged out
loginctl enable-linger $USER
```

### Service management

```bash
systemctl --user status sentinel     # Check status
systemctl --user restart sentinel    # Restart after code changes
journalctl --user -u sentinel -f     # View live logs
systemctl --user stop sentinel       # Stop
```

## Project Structure

```
sentinel/
├── back/                  # Rust backend
│   ├── Cargo.toml
│   ├── src/
│   │   ├── main.rs        # HTTP server, static file serving
│   │   ├── graphql/       # GraphQL schema, queries, mutations
│   │   ├── agent/         # LLM orchestrator (ReAct loop)
│   │   ├── llm/           # Provider abstraction (Anthropic, OpenAI)
│   │   ├── tools/         # System check tools + executor + sanitizer
│   │   ├── findings/      # Finding persistence
│   │   ├── scheduler/     # Scan scheduling
│   │   └── telegram/      # Telegram notifications
│   ├── data/              # Runtime data (config, reports)
│   └── prompts/           # LLM system prompts
├── front/                 # Frontend (served by backend)
│   ├── index.html         # Entry point
│   ├── app.jsx            # Main React app
│   ├── api.jsx            # GraphQL client
│   ├── report_view.jsx    # Report display
│   ├── scan_view.jsx      # Scan progress
│   ├── home_view.jsx      # Landing page
│   ├── panels.jsx         # Settings panel
│   ├── styles.css         # Themes and layout
│   └── data.jsx           # Mock data
├── docs/                  # Design specs
├── run.sh                 # Launch script
└── CLAUDE.md              # AI development instructions
```

## Configuration

Settings are stored in `back/data/config.json` and persisted across restarts. You can configure:

| Setting | Description |
|---------|-------------|
| Provider | `anthropic` or `openai_compatible` |
| API Key | Your LLM provider API key |
| Base URL | Custom endpoint for OpenAI-compatible providers |
| Model | Model name (e.g., `claude-sonnet-4-20250514`) |
| Context Window | Token limit (auto-filled per model) |
| Scan Depth | `quick`, `standard`, or `deep` |

## Security Design

- **Read-only**: The tool executor enforces a command allowlist and blocks all write operations (`rm`, `mv`, `chmod`, `systemctl start/stop`, shell redirections, etc.)
- **Prompt injection defense**: All tool outputs are wrapped in `<tool_output trust="none">` tags and scanned for injection patterns before reaching the LLM
- **Evidence-based findings**: Every finding must include raw evidence from tool output — the LLM cannot fabricate findings
- **API keys**: Stored locally only, never exposed via GraphQL queries

## License

MIT
