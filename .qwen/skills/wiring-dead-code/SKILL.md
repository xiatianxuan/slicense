---
name: wiring-dead-code
description: Finding #[allow(dead_code)] items in slicense and connecting them to CLI commands — the repeatable recipe
source: auto-skill
extracted_at: '2026-06-06T08:02:16.101Z'
---

## Wiring dead code into slicense CLI commands

slicense has several `#[allow(dead_code)]` items — code that is implemented but never called. These are low-effort, high-reward targets for new features.

### Step 1: Find dead code

```bash
rg "#\[allow\(dead_code\)\]" src/ -A 2
```

This reveals functions/fields that exist but are unused.

**Why:** These were intentionally written but never wired to CLI commands. They already have tests and correct logic — just need a command to invoke them.

### Step 2: Check if the function is truly ready

Read the function body. If it has comments like `// 这里可以扩展为从 URL 下载插件`, it may need additional implementation. If it's a complete function with proper logic (no `todo!()`, no ignored parameters beyond what's reasonable), it's ready.

### Step 3: Create a CLI command using the adding-cli-subcommand skill

Follow the standard recipe:
1. Create `src/cli/<name>_cmd.rs`
2. Declare `mod <name>_cmd` in `cli/mod.rs`
3. Add `Commands::<Name>` variant
4. Add match arm in `run()`

### Step 4: Remove the `#[allow(dead_code)]` attribute

Once the function is called from the new command, remove the attribute. This makes the compiler help catch future regressions.

### Known dead code inventory (as of 2026-06-06)

| File | Item | Status |
|------|------|--------|
| `src/utils/cargo.rs` | `get_dependency_version()` | ✅ → `slicense version` |
| `src/utils/network.rs` | `CratesIoClient::get_latest_version()` | ✅ → `slicense outdated` |
| `src/tree.rs` | `group_by_type()` | ✅ → `slicense tree --group-by-license` |
| `src/models/license.rs` | `License` struct, `LicenseCompatibility` struct, `get_template()` | ✅ → `slicense info` |
| `src/core/reporter.rs:12` | Some reporter function | Still dead |
| `src/utils/network.rs` | `CrateResponse`, `CrateInfo`, `VersionInfo.repository` | Struct fields, low priority |
| `src/tree.rs` | `visualize_graphviz()` | Exposed via `tree --format dot` |

### Dead code wiring patterns by category

**Pattern A: Direct wrap** — the dead function is already complete, just create a thin CLI command that calls it.
- Example: `get_dependency_version()` → `slicense version <package>`
- Files: only `cli/<name>_cmd.rs` + `cli/mod.rs`

**Pattern B: Enrich and expose** — the dead function needs a richer wrapper that adds formatting, error handling, or multi-ecosystem support.
- Example: `get_latest_version()` → `slicense outdated` (added npm/pip/go support alongside Cargo)
- Files: `registry.rs` (add methods) + `cli/<name>_cmd.rs` + `cli/mod.rs`

**Pattern C: Make public and integrate** — the dead code is already correct, just needs `pub` visibility and integration into an existing command.
- Example: `group_by_type()` → made `pub`, called from `tree --group-by-license`
- Files: core module (remove `#[allow(dead_code)]`, add pub) + existing `cli/<name>_cmd.rs`

### Anti-pattern: Don't force it

If a dead code function doesn't clearly map to a useful CLI command, leave it. Not every unused function needs a command. Focus on items that solve a real user problem (like `get_latest_version` → `slicense outdated`, or `group_by_type` → `tree --group-by-license`).
