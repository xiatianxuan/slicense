---
name: adding-cli-subcommand
description: Adding a new subcommand to the slicense Rust CLI — the full recipe from CLI definition to match arm. 74 subcommands and counting.
source: auto-skill
extracted_at: '2026-06-06T12:19:36.344Z'
---

## Adding a new CLI subcommand to slicense

Slicense currently has 74 subcommands (built across 6+ rounds). This project uses a layered pattern: `cli/mod.rs` defines the Clap struct + dispatch, and each subcommand lives in `src/cli/<name>_cmd.rs`. The dispatch function in `cli/mod.rs` is `async fn run(cli: Cli) -> anyhow::Result<()>`.

### Step 1: Create the implementation file

Create `src/cli/<name>_cmd.rs` with an async `run()` function:

```rust
use anyhow::Result;
use std::path::PathBuf;

pub async fn run(path: PathBuf, /* relevant params */) -> Result<()> {
    // implementation
    Ok(())
}
```

**Why:** All commands follow this signature — `async fn run(...) -> Result<()>`. The `cli/mod.rs` dispatch expects this. When the command takes a `path` argument, always use `PathBuf` with `#[arg(default_value = ".")]`.

**How to apply:** For any new command, start with this skeleton. If the command has sub-actions (like `config`, `hooks`, `plugins`), define a public enum for those actions in the same file and pattern-match inside `run()`.

### Step 2: Declare the module

In `src/cli/mod.rs`, add `mod <name>_cmd;` to the module declarations block near the top (currently ~70 module declarations). Keep modules alphabetically with the existing ones.

### Step 3: Add the Clap command variant

In `src/cli/mod.rs`, add a variant to the `Commands` enum inside `#[derive(Subcommand)]`:

```rust
/// Description shown in --help (keep it one line)
<Name> {
    /// Path to the project directory
    #[arg(default_value = ".")]
    path: PathBuf,
    // additional flags...
},
```

**Why:** Clap derives the CLI parser from this enum. Each variant becomes a `slicense <name>` subcommand. The doc comment becomes the `--help` description.

### Step 4: Wire the match arm

In the `run(cli: Cli)` function near the end of `cli/mod.rs`, add a match arm after existing commands (maintain the same order as enum variants):

```rust
Commands::<Name> { path, /* fields */ } => <name>_cmd::run(path, /* args */).await,
```

### Step 5: Verify

```bash
cargo check                              # fast compile check
cargo test                               # run existing tests (do NOT break them)
cargo run -- <name> --help               # verify CLI help renders
```

### Pattern for commands with sub-actions

For commands like `plugins` / `hooks` / `config` / `ci` that have sub-actions, there are two approaches:

**Approach A (enum in cmd file + mapping in cli/mod.rs):** Define a public enum in the cmd file (e.g., `PluginsAction`), then in `cli/mod.rs` define a separate `#[derive(Subcommand)]` enum and map it in the match arm:

```rust
// cli/mod.rs
#[derive(Subcommand)]
pub enum PluginsAction {
    List,
    Install { name: String, url: Option<String> },
    Uninstall { name: String },
}

// match arm
Commands::Plugins { action } => {
    let action = match action {
        PluginsAction::List => plugins_cmd::PluginsAction::List,
        PluginsAction::Install { name, url } => plugins_cmd::PluginsAction::Install { name, url },
        PluginsAction::Uninstall { name } => plugins_cmd::PluginsAction::Uninstall { name },
    };
    plugins_cmd::run(action).await
}
```

**Why:** This approach is needed when Clap derive requires the enum in the same module as the parent `#[derive(Subcommand)]`. The cmd file gets a structurally identical enum and the match arm converts between them.

**Approach B (define sub-action enum directly in cli/mod.rs — simpler):** Define the sub-action enum and its `run()` dispatch entirely in `cli/mod.rs`, and have the cmd file import it via `use super::CacheAction;`:

```rust
// cli/mod.rs — define right after Commands enum
#[derive(Subcommand)]
pub enum CacheAction {
    Clear,
    Stats,
}

// match arm — direct, no mapping needed
Commands::Cache { action } => cache_cmd::run(action).await,

// cache_cmd.rs
use super::CacheAction;

pub async fn run(action: CacheAction) -> Result<()> {
    match action {
        CacheAction::Clear => run_clear().await,
        CacheAction::Stats => run_stats().await,
    }
}
```

**Why:** Simpler — no enum mapping boilerplate. Use this when the action enum only needs to exist for Clap parsing and the cmd file can reference it via `super::`. The trade-off is that the enum definition lives in `cli/mod.rs` rather than being co-located with the implementation.

**Guideline:** Use Approach A when the cmd file needs to re-export or customize the enum type. Use Approach B for simple cases where the cmd file just pattern-matches the Clap-parsed value.

### Pattern for single-package commands

Commands like `version`, `why` take a package name as a positional argument:

```rust
Version {
    /// Package name to look up
    package: String,
    /// Path to the project directory
    #[arg(default_value = ".")]
    path: PathBuf,
},
```

The positional `package: String` (no `#[arg]` on the field) makes it required. Order matters: positional args first, then named args.

### Checklist of files to modify

- `src/cli/<name>_cmd.rs` — **create**
- `src/cli/mod.rs` — add `mod` declaration, command variant, match arm
