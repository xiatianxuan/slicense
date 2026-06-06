---
name: global-offline-flag
description: Adding a global --offline flag that gates all network operations in slicense — atomic static + init + check pattern
source: auto-skill
extracted_at: '2026-06-06T08:43:41.616Z'
---

## Adding a global `--offline` flag to slicense

This pattern adds a global `--offline` flag that suppresses all HTTP/network calls, making the CLI operable from cache-only data. It follows a **static atomic → init → check** architecture.

### Step 1: Add static atomic + accessors in `output.rs`

`output.rs` already manages global state (`OUTPUT_CONFIG`). Add the offline flag there:

```rust
use std::sync::atomic::{AtomicBool, Ordering};

pub static OFFLINE: AtomicBool = AtomicBool::new(false);

pub fn init_offline(offline: bool) {
    OFFLINE.store(offline, Ordering::Release);
}

pub fn is_offline() -> bool {
    OFFLINE.load(Ordering::Acquire)
}
```

**Why:** `output.rs` is initialized early in the dispatch path and already has `OnceLock` / global state management. Adding the offline flag here avoids creating a new module and keeps the init sequence linear. `AtomicBool` with `Ordering::Release`/`Acquire` is sufficient — no mutex needed for a single boolean.

### Step 2: Add `--offline` to the Cli struct

In `cli/mod.rs`:

```rust
#[derive(Parser)]
pub struct Cli {
    // ... other fields ...

    /// Offline mode: use cache only, no network requests
    #[arg(long, global = true)]
    pub offline: bool,
}
```

**Why:** `global = true` makes it available before any subcommand (e.g., `slicense --offline detect` works the same as `slicense detect --offline`). Clap handles this automatically.

### Step 3: Initialize offline mode in the dispatch function

In `cli/mod.rs`'s `run(cli: Cli)`:

```rust
// Add after the color/no_color block
crate::output::init_offline(cli.offline);
```

**Why:** Must happen **before** any command's `run()` executes, because commands create network clients that check the flag. `init_offline()` sets the atomic that clients read.

### Step 4: Check the flag in network clients

**Pattern A — RegistryClient (async, &self):** Each query method checks offline first, returning only cached data:

```rust
pub async fn get_npm_license(&self, name: &str, version: &str) -> Result<Option<String>> {
    if crate::output::is_offline() {
        let key = Self::cache_key("npm", name, version);
        let cache = self.cache.lock().await;
        return Ok(cache.get(&key).cloned().flatten());
    }
    // ... existing cache check + HTTP call ...
}
```

The offline check goes **before** the existing in-memory cache check, because both cache and HTTP code run after it, and the early return is cleaner.

**Pattern B — CratesIoClient (async, &mut self):** Same approach, but the early return inserts `None` into the in-memory cache to avoid re-checking:

```rust
pub async fn get_license(&mut self, name: &str, version: &str) -> Result<Option<String>> {
    // ... existing cache checks ...
    
    if crate::output::is_offline() {
        self.cache.insert(cache_key, None);
        return Ok(None);
    }
    
    // ... HTTP call ...
}
```

**Pattern C — Latest-version queries (no cache to fall back to):** Just return `None` immediately:

```rust
pub async fn get_npm_latest_version(&self, name: &str) -> Result<Option<String>> {
    if crate::output::is_offline() {
        return Ok(None);
    }
    // ... HTTP call ...
}
```

### Full list of methods to gate

| Client | Methods | Pattern |
|--------|---------|---------|
| `RegistryClient` | `get_npm_license`, `get_pypi_license`, `get_go_license`, `get_maven_license` | A (return cached if exists) |
| `RegistryClient` | `get_npm_latest_version`, `get_pypi_latest_version`, `get_go_latest_version` | C (return None) |
| `CratesIoClient` | `get_license` | B (insert None into memory cache + return None) |
| `CratesIoClient` | `get_latest_version` | C (return None) |

### Checklist

- [ ] Add `static OFFLINE: AtomicBool` + `init_offline()` + `is_offline()` in `output.rs`
- [ ] Add `#[arg(long, global = true)] pub offline: bool` to `Cli` in `cli/mod.rs`
- [ ] Call `crate::output::init_offline(cli.offline)` in `run()`
- [ ] Modify each network-query method in `registry.rs` and `utils/network.rs`
- [ ] Verify: `cargo build` (no new warnings)
