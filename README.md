# RoK Loot Watcher

[English](README.md) | [Tiếng Việt](README.vi.md)

Inspired by: [rokbattles](https://github.com/rokbattles/rokbattles)

A high-performance Windows desktop application and CLI tool that monitors the Rise of Kingdoms `mailcache` directory in real-time. It decodes proprietary Lilith binary mail structures, aggregates PvE loot, gathering yields, and PvP battle telemetry inside a persistent SQLite WAL vault, synchronizes records to Supabase Cloud, and runs in a Tauri v2 desktop shell powered by React 19, TypeScript, and Tailwind CSS.

---

## Key Features

### 1. Real-Time Lilith Mail Ingestion
- Monitors `mailcache` in real time using Windows full-share file flags (`FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`) with zero file locks or game interference.
- Decodes Lilith binary serialization tags (`0x00` Null, `0x01` Bool, `0x02` U8, `0x03` F64, `0x04` String, `0x05` Table, `0xFF` End).
- Multi-threaded batch decoding via Rayon (`MAIL_DECODE_BATCH_SIZE`) with batch fast-skip indexing to bypass already-processed mails without per-file SQLite round trips.
- Automatic multi-account separation and UID isolation (`player_<uid>`).

### 2. SQLite History Vault & Deduplication
- Persistent local SQLite database (`rok_history_vault.db`) in WAL mode with connection busy timeouts, atomic transactions, and automatic schema migration from legacy JSON vaults.
- Constant-time deduplication on report identifiers and automatic raw binary backup to `mail_vault/`.
- Safe `.tmp` write + atomic rename exports for CSV and JSON, plus clipboard summaries.

### 3. PvP Combat, Troop Trades & AP Economics
- **PvP Telemetry**: Classifies field battles, rallies, and garrison defenses; computes Kill Points (`T1=0.2`, `T2=2`, `T3=4`, `T4=10`, `T5=20`), kill tiers, and troop trade ratios; resolves primary and secondary commanders via `commanders.yaml`.
- **AP Economics Timeline**: Dual-axis SVG combo timeline tracking daily AP consumption vs. speedup gains (`minutes / 1,000 AP`), plus AP potion rebate tracking.
- **Target Efficiency Benchmarks**: Ranks Barbarian Forts, Motte and Bailey, Chained Barbarians, and resource gathering over UTC+7 (Vietnam Time) rolling windows.

### 4. In-Game HUD Overlay
- Transparent, borderless WebView2 overlay tracking the active Rise of Kingdoms window with DPI-aware geometry and Win32 click-through (`WS_EX_TRANSPARENT | WS_EX_LAYERED`).
- Global hotkey `Ctrl+Shift+H` cycles display modes (`Cards` → `MiniHud` → `Combined` → `Hidden`), alongside dedicated Troop Trade HUD data and inactivity auto-fade.

### 5. LB Asset Studio
- Built-in Unity `.lb` asset bundle inspector and repacker (`LbStudioView`) featuring sprite/atlas inspection, interactive 3D mesh preview, material editing, text asset editing, and batch extraction.

### 6. Supabase Cloud Sync & Auto-Updater
- Background actor-based synchronization (`CloudSyncWorker`) with batch upserts (`resolution=merge-duplicates`), smart exponential backoff, offline queue, and cross-device restore.
- Local loopback Google OAuth server with CSRF state verification.
- In-app GitHub Releases auto-updater (`UpdateModal`) backed by automated CI/CD release builds (`.github/workflows/release.yml`).

### 7. Desktop Shell & Localization
- Tauri v2 + React 19 + TypeScript + Tailwind CSS UI with virtualized battle logs, dark/light themes, command palette, embedded `loot.json` item catalog, bilingual UI (English / Vietnamese), system tray support, and Windows Registry autostart.

---

## Getting Started

### GUI Mode
Launch `rok_watcher.exe`. The application scans standard drive letters to locate your Rise of Kingdoms `mailcache` path automatically, or lets you configure a custom path in **Settings**.

### CLI Mode
Run quick audits, analytics, and exports directly from PowerShell or Command Prompt:

```powershell
# Analyze all targets and output a JSON summary
.\rok_watcher.exe --cli --mode all-targets --json

# Analyze Motte and Bailey rallies over the last 7 days
.\rok_watcher.exe --cli --mode motte --days 7

# Analyze resource gathering over the last 30 days
.\rok_watcher.exe --cli --mode gathering --days 30

# View all available CLI flags
.\rok_watcher.exe --help
```

---

## Cloud Sync Setup (Supabase)

To enable cloud backup and multi-device synchronization:

1. Create a project on [Supabase](https://supabase.com).
2. Open the **SQL Editor** in the Supabase Dashboard and run [`resources/supabase_migration_report_records.sql`](resources/supabase_migration_report_records.sql).
3. Enable the **Google Provider** under **Authentication → Providers**.
4. In RoK Loot Watcher, navigate to **Settings → Cloud Sync**, enter your Supabase URL and Anon Key, and click **Login with Google**.

---

## Development & Build Workflow

### Prerequisites
- Rust 1.77+ (2021 edition)
- Node.js 18+ and npm
- Visual Studio C++ Build Tools (Windows)

### Commands

```powershell
# 1. Install UI dependencies
npm --prefix ui install

# 2. Build React UI
npm --prefix ui run build

# 3. Run unit and integration tests (274 tests)
cargo test

# 4. Run Clippy checks
cargo clippy -- -D warnings

# 5. Build optimized release binary
cargo build --release

# 6. Copy release binary to project root
Copy-Item -Force .\target\release\rok_watcher.exe .\rok_watcher.exe
```

---

## Architecture Overview

```text
roklootswatcher/
├── src/
│   ├── lib.rs                  # Library root & compatibility re-exports
│   ├── main.rs                 # Entry point, CLI parser, single-instance & GUI bootstrap
│   ├── domain/
│   │   ├── model/              # Core types (ReportRecord, BattleReport, combat/config/records)
│   │   └── loot_catalog.rs     # Embedded loot.json catalog & resource pack resolver
│   ├── pipeline/
│   │   ├── lilith_stream.rs    # Binary stream parser for Lilith mail cache format
│   │   ├── classifier/         # Mail classification, rewards, commanders & PvP extraction
│   │   ├── watcher/            # Debounced filesystem watcher & batch decode runner
│   │   ├── analyzer/           # UTC+7 filtering, AP economics & PvP trade math
│   │   └── exporters.rs        # Atomic CSV & JSON exporters
│   ├── storage/
│   │   ├── vault/              # SQLite WAL engine, FastSkipIndex, queries & tests
│   │   ├── vault_migrate.rs    # Schema initialization & legacy vault migrations
│   │   └── cloud_sync/         # Background actor worker, Supabase REST API & loopback OAuth
│   ├── platform/
│   │   ├── overlay_tracker/    # RoK window geometry tracker & Ctrl+Shift+H hotkey listener
│   │   ├── updater.rs          # GitHub Releases auto-updater & binary hot-swap runner
│   │   ├── autostart.rs        # Windows Registry autostart manager
│   │   └── single_instance.rs  # Windows Mutex & window activation signaling
│   ├── lb_studio/              # Unity .lb bundle parser, texture/mesh/material extractors & repacker
│   └── tauri_app/              # Tauri v2 backend commands, DTOs, LB commands & overlay window manager
├── ui/                         # React 19 + TypeScript + Tailwind CSS frontend
│   └── src/
│       ├── api/                # Tauri IPC wrappers & mock fallback
│       ├── store/              # Central React state store & Tauri event subscriptions
│       ├── features/           # dashboard, battles, inventory, settings, overlay, lb-studio
│       ├── components/         # Titlebar, Sidebar, GlobalFilterBar, InspectorDrawer, UpdateModal
│       ├── utils/              # Commander portraits, NPC lookup & resource formatting
│       └── i18n.ts             # Bilingual localization (EN/VI)
├── tests/                      # Integration tests
└── resources/                  # Supabase SQL schema, icons, templates & static assets
```

---

## License

Personal and community use for Rise of Kingdoms players. Distributed under the terms of the project repository.
