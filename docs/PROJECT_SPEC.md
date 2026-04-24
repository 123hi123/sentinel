# Sentinel — AI-Powered Personal Computer Security Audit Agent

## Project Overview

Sentinel is a read-only, AI-driven security audit tool for personal computers.
It combines deterministic system collectors with LLM-based analysis to produce
actionable security reports for non-technical users.

**Core philosophy:** Collectors gather facts. AI interprets them. Users get clarity.

## Architecture

```
┌─────────────────────────────────────────────────────┐
│                   Web Frontend                       │
│            (HTML + Vanilla JS + GraphQL)             │
└──────────────────────┬──────────────────────────────┘
                       │ GraphQL (HTTP POST /graphql)
┌──────────────────────▼──────────────────────────────┐
│                 Rust Backend                          │
│  ┌─────────────┐ ┌──────────┐ ┌──────────────────┐  │
│  │ GraphQL API  │ │ LLM      │ │ Tool Executor    │  │
│  │ (async-gql)  │ │ Harness  │ │ (read-only       │  │
│  │              │ │          │ │  sandboxed)       │  │
│  └──────┬───────┘ └────┬─────┘ └────────┬─────────┘  │
│         │              │                │             │
│  ┌──────▼──────────────▼────────────────▼─────────┐  │
│  │              Agent Orchestrator                  │  │
│  │  Plan → Execute → Verify → Report               │  │
│  └──────────────────────┬──────────────────────────┘  │
│                         │                             │
│  ┌──────────────────────▼──────────────────────────┐  │
│  │           Context Manager                        │  │
│  │  - Token counting & compaction                   │  │
│  │  - Finding persistence (findings.jsonl)          │  │
│  │  - Session state management                      │  │
│  └─────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────┘
```

## Tech Stack

| Layer       | Technology                                |
|-------------|-------------------------------------------|
| Frontend    | HTML5 + CSS3 + Vanilla JS (no framework)  |
| API         | GraphQL over HTTP                         |
| Backend     | Rust (tokio + async-graphql + reqwest)     |
| LLM         | Anthropic API + OpenAI-compatible API      |
| Data        | JSON files (findings.jsonl, state.json)    |
| Platform    | Linux / macOS / Windows                    |

## Key Design Decisions

### 1. Read-Only Agent
- The agent NEVER writes to the host system
- All tools are read-only shell commands
- Tool executor enforces an allowlist before execution
- Any command containing write-like operations is rejected

### 2. LLM Provider Flexibility
- Support Anthropic native API (Claude)
- Support OpenAI-compatible API format (for local models, OpenAI, etc.)
- User can provide their own API key
- User can configure model name and context window size per provider

### 3. Context Window Management
- Track token usage per conversation turn
- When approaching context limit (configurable, e.g., 80% of max):
  - Summarize completed phases into a compact finding list
  - Persist raw findings to findings.jsonl on disk
  - Reset conversation with summary + remaining plan
- Each tool output is immediately processed into Finding[] by a "scribe" pass
- Orchestrator never sees raw tool output, only structured findings

### 4. Prompt Injection Defense
- Tool outputs wrapped in explicit <tool_output trust="none"> delimiters
- Harness-level regex scanning for common injection patterns
- Structural output enforcement via JSON schema
- Injection attempts flagged as security findings
- Dual-verification pass for "clean" reports

### 5. Cross-Platform
- Platform detected at startup via os_info
- Tool definitions include per-platform command variants
- Unified Finding schema regardless of platform
- Graceful degradation when platform-specific tools unavailable

## Directory Structure

```
sentinel/
├── Cargo.toml
├── src/
│   ├── main.rs                 # Entry point, HTTP server
│   ├── graphql/
│   │   ├── mod.rs
│   │   ├── schema.rs           # GraphQL schema definition
│   │   ├── query.rs            # Query resolvers
│   │   ├── mutation.rs         # Mutation resolvers
│   │   └── subscription.rs     # Real-time scan updates
│   ├── agent/
│   │   ├── mod.rs
│   │   ├── orchestrator.rs     # Main ReAct loop
│   │   ├── planner.rs          # Audit plan generation
│   │   ├── context.rs          # Context window management
│   │   ├── verifier.rs         # Finding verification / anti-hallucination
│   │   └── reporter.rs         # Report generation
│   ├── llm/
│   │   ├── mod.rs
│   │   ├── provider.rs         # Provider trait
│   │   ├── anthropic.rs        # Anthropic API client
│   │   ├── openai_compat.rs    # OpenAI-compatible API client
│   │   └── types.rs            # Message, ToolUse, ToolResult types
│   ├── tools/
│   │   ├── mod.rs
│   │   ├── registry.rs         # Tool registration & dispatch
│   │   ├── executor.rs         # Sandboxed command execution
│   │   ├── sanitizer.rs        # Output sanitization & injection detection
│   │   ├── network.rs          # Port scanning, firewall checks
│   │   ├── accounts.rs         # User, sudo, privilege analysis
│   │   ├── packages.rs         # Package audit, CVE lookup
│   │   ├── persistence.rs      # Autorun, cron, LaunchAgent checks
│   │   ├── ssh.rs              # SSH configuration audit
│   │   ├── kernel.rs           # Sysctl, boot security
│   │   ├── filesystem.rs       # SUID, permissions, integrity
│   │   ├── encryption.rs       # Disk encryption status
│   │   └── platform/
│   │       ├── linux.rs         # Linux-specific commands
│   │       ├── macos.rs         # macOS-specific commands
│   │       └── windows.rs       # Windows-specific commands
│   ├── findings/
│   │   ├── mod.rs
│   │   ├── schema.rs           # Finding struct & JSON schema
│   │   ├── store.rs            # findings.jsonl read/write
│   │   └── scoring.rs          # Severity calculation
│   └── config/
│       ├── mod.rs
│       └── settings.rs         # App configuration
├── frontend/
│   ├── index.html              # Single-page app
│   ├── style.css
│   └── app.js                  # GraphQL client + UI logic
├── prompts/
│   ├── system.md               # Main system prompt
│   ├── scribe.md               # Tool output → Finding[] prompt
│   ├── verifier.md             # Finding verification prompt
│   └── reporter.md             # Report generation prompt
├── baselines/
│   ├── cis_linux.json          # CIS Benchmark rules (Linux)
│   ├── cis_macos.json          # CIS/mSCP rules (macOS)
│   ├── cis_windows.json        # CIS Benchmark rules (Windows)
│   └── arch_specific.json      # Arch Linux specific rules
└── tests/
    ├── mock_outputs/            # Fake tool outputs for testing
    └── integration/
```
