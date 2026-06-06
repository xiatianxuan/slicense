---
name: persistent-audit-log-json
description: Append-only JSON log file pattern for persisting audit/state records across CLI runs — with record/show/clear sub-commands
source: auto-skill
extracted_at: '2026-06-06T12:19:36.344Z'
---

## Persistent audit log using JSON file

When a CLI tool needs to track state across invocations (audit records, snapshots, change history), a simple JSON file stored in the project directory works well — no database dependency needed.

### File structure

```
.<tool-name>-audit-log.json   ← single JSON file in project root
```

The file is a flat JSON array of records:

```json
[
  {
    "timestamp": "2026-06-06T12:00:00Z",
    "project_name": "my-project",
    "total_deps": 42,
    "copyleft_count": 3,
    "unknown_count": 1,
    "project_license": "MIT",
    "status": "issues"
  }
]
```

### Why this pattern

- **No external dependency** — pure JSON, no SQLite/protobuf needed
- **Human-readable** — users can inspect the log with any text editor
- **Append-semantics** — records are pushed to a vec, not truly append-only (whole file is rewritten). Fine for CLI tools with infrequent writes.
- **Easy to diff/share** — can be committed to git or sent as CI artifact

### Implementation pattern

```rust
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const LOG_FILE: &str = ".tool-audit-log.json";

// Public entry point — takes a sub-action enum from mod.rs
pub fn run(path: PathBuf, action: LogAction) -> Result<()> {
    match action {
        LogAction::Record => run_record(path),
        LogAction::Show { limit } => run_show(path, limit),
        LogAction::Clear => run_clear(path),
    }
}

// Load existing log (empty vec if file doesn't exist)
fn load_log(path: &PathBuf) -> Vec<AuditRecord> {
    let log_path = path.join(LOG_FILE);
    if log_path.exists() {
        let content = std::fs::read_to_string(&log_path).unwrap_or_default();
        serde_json::from_str(&content).unwrap_or_default()
    } else {
        Vec::new()
    }
}

// Write entire log (`serde_json::to_string_pretty` for readability)
fn save_log(path: &PathBuf, records: &[AuditRecord]) -> Result<()> {
    let log_path = path.join(LOG_FILE);
    let json = serde_json::to_string_pretty(records)?;
    std::fs::write(&log_path, json)?;
    Ok(())
}
```

### Record action

Detect current state, append to log:

```rust
fn run_record(path: PathBuf) -> Result<()> {
    let state = /* detect current state */;
    let mut records = load_log(&path);
    records.push(state);
    save_log(&path, &records)?;
    println!("Record saved (total: {})", records.len());
    Ok(())
}
```

### Show action

Reverse-chronological display with limit:

```rust
fn run_show(path: PathBuf, limit: usize) -> Result<()> {
    let records = load_log(&path);
    let shown: Vec<_> = records.iter().rev().take(limit).collect();
    for r in shown.iter().rev() {
        let status = if r.status == "clean" { "✓".green() } else { "⚠".yellow() };
        println!("{}  {}  {} deps  (cp:{})", status, r.timestamp, r.total_deps, r.copyleft_count);
    }
    Ok(())
}
```

### Clear action

```rust
fn run_clear(path: PathBuf) -> Result<()> {
    save_log(&path, &[])?;
    println!("Audit log cleared");
    Ok(())
}
```

### Integration with CLI

Define the sub-action enum in `cli/mod.rs` (Approach B from the adding-cli-subcommand skill) and import via `use super::LogAction;`:

```rust
// cli/mod.rs
#[derive(Subcommand)]
pub enum LogAction {
    Record,
    Show { #[arg(short, long, default_value = "20")] limit: usize },
    Clear,
}

// match arm
Commands::AuditLog { path, action } => audit_log_cmd::run(path, action),

// audit_log_cmd.rs
use super::LogAction;
```

### When to NOT use this pattern

- For **large datasets** (thousands of records): the whole file is read/written each time. Use SQLite.
- For **concurrent access**: file is not locked. Use SQLite.
- For **append-only requirements**: the entire array is rewritten. Use SQLite or a true log file.
