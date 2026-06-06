---
name: snapshot-management-pattern
description: Create/diff/list/export lifecycle for capturing and comparing project state snapshots — useful for compliance tracking over time
source: auto-skill
extracted_at: '2026-06-06T12:19:36.344Z'
---

## Snapshot management (create / diff / list / export)

When a CLI tool needs to capture project state over time (for compliance tracking, audit, drift detection), a snapshot lifecycle is useful. Snapshots are stored as JSON files in a `.tool-snapshots/` directory, one file per snapshot.

### Directory structure

```
.slicense-snapshots/
├── 20260101_120000.json      ← timestamp-based snapshot
├── pre-release-1.json        ← named snapshot
└── baseline.json             ← named snapshot
```

### Why this pattern

- **Independent files** — no single file grows. Pruning is just deleting files.
- **Timestamps or names** — users can create snapshots with meaningful names.
- **Diffable** — compare any two snapshots to see what changed.
- **Portable** — share snapshot files as compliance artifacts.

### Sub-command enum

```rust
#[derive(Subcommand)]
pub enum SnapAction {
    Create {
        /// Snapshot name (default: timestamp)
        #[arg(short, long)]
        output: Option<String>,
    },
    Compare {
        /// From snapshot name
        from: String,
        /// To snapshot name
        to: String,
    },
    List,
    Export {
        /// Snapshot name
        snap: String,
        /// Output file path
        #[arg(short, long)]
        output: PathBuf,
    },
}
```

### Implementation

```rust
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

fn get_snap_dir(path: &PathBuf) -> PathBuf {
    path.join(".slicense-snapshots")
}
```

#### Create — capture current state as JSON

```rust
fn run_create(path: PathBuf, name: Option<String>) -> Result<()> {
    let snap_name = name.unwrap_or_else(|| {
        chrono::Utc::now().format("%Y%m%d_%H%M%S").to_string()
    });

    let state = /* capture current project state */;

    let snapshot = Snapshot {
        name: snap_name.clone(),
        timestamp: chrono::Utc::now().to_rfc3339(),
        items: state,
    };

    let dir = get_snap_dir(&path);
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("{}.json", snap_name));
    std::fs::write(&file, serde_json::to_string_pretty(&snapshot)?)?;

    println!("Snapshot '{}' created ({} items)", snap_name, snapshot.items.len());
    Ok(())
}
```

#### Compare — diff any two snapshots

```rust
fn run_diff(path: PathBuf, from: String, to: String) -> Result<()> {
    let dir = get_snap_dir(&path);
    let snap1 = load_snap(&dir, &from)?;
    let snap2 = load_snap(&dir, &to)?;

    let map1: HashMap<_, _> = snap1.items.iter().map(|i| (&i.name, i)).collect();
    let map2: HashMap<_, _> = snap2.items.iter().map(|i| (&i.name, i)).collect();

    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut changed = Vec::new();

    for (name, item) in &map2 {
        if !map1.contains_key(name) {
            added.push((*name).clone());
        } else if let Some(old) = map1.get(name) {
            if old.value != item.value {
                changed.push(((*name).clone(), old.value.clone(), item.value.clone()));
            }
        }
    }
    for name in map1.keys() {
        if !map2.contains_key(name) {
            removed.push((*name).clone());
        }
    }

    println!("Diff: {} → {}", from, to);
    for a in &added { println!("  + {}", a); }
    for r in &removed { println!("  - {}", r); }
    for (name, old, new) in &changed {
        println!("  ~ {}  {} → {}", name, old, new);
    }
    Ok(())
}
```

#### List — show all snapshots

```rust
fn run_list(path: PathBuf) -> Result<()> {
    let dir = get_snap_dir(&path);
    if !dir.exists() {
        println!("No snapshots found");
        return Ok(());
    }
    let mut snaps: Vec<String> = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map(|ext| ext == "json").unwrap_or(false))
        .map(|e| e.path().file_stem().unwrap().to_string_lossy().to_string())
        .collect();
    snaps.sort();
    for s in &snaps {
        println!("  • {}", s);
    }
    Ok(())
}
```

#### Helper to load a single snapshot

```rust
fn load_snap(dir: &PathBuf, name: &str) -> Result<Snapshot> {
    let file = dir.join(format!("{}.json", name));
    let content = std::fs::read_to_string(&file)
        .context(format!("Snapshot '{}' not found", name))?;
    Ok(serde_json::from_str(&content)?)
}
```

### Data model

```rust
#[derive(Serialize, Deserialize)]
struct Snapshot {
    name: String,
    timestamp: String,
    project_name: String,
    items: Vec<SnapshotItem>,
}

#[derive(Serialize, Deserialize)]
struct SnapshotItem {
    name: String,
    value: String,
}
```

### Key design decisions

- **One file per snapshot** — avoids rewriting a monolithic file. Deleting old snapshots is just deleting files.
- **JSON pretty-print** — snapshots are human-readable and can be checked into git.
- **tokio::runtime::Runtime::new()?** for sync functions needing async detect — spawn a temporary runtime rather than making the whole function async.
