---
name: git-license-history-tracking
description: Using git log with custom format and path filters to extract license-related change history from a repository
source: auto-skill
extracted_at: '2026-06-06T12:19:36.344Z'
---

## Git-based license history tracking

When you need to show a timeline of license-related changes in a git repository, use `git log` with a custom output format and path filters to extract only the relevant commits.

### Core approach

Run `git log` with `--format` to produce a pipe-delimited structured output, filter to paths that are relevant to licensing:

```
git log --oneline --format="%H|%h|%ai|%s" -- <list-of-relevant-paths>
```

### Why pipe-delimited format?

- `%H` — full commit hash (for linking/referencing)
- `%h` — short hash (for display)
- `%ai` — author date in ISO 8601 format (sortable, parseable)
- `%s` — subject/message (for human reading)
- `|` delimiter — safe because none of the above fields contain pipes

### Why NOT standard git log options

- `--oneline` loses the full hash and the structured date
- `--pretty=format:` with spaces is hard to parse reliably (commit messages contain spaces)

### Implementation

```rust
use std::path::PathBuf;
use std::process::Command;

pub fn run(path: PathBuf, limit: usize) -> Result<()> {
    let git_dir = path.join(".git");
    if !git_dir.exists() {
        anyhow::bail!("Not a git repository");
    }

    let output = Command::new("git")
        .args([
            "log", "--oneline",
            &format!("-{}", limit),
            "--format=%H|%h|%ai|%s",
            "--",
            "LICENSE", "LICENSE.txt", "LICENSE.md", "COPYING",
            "Cargo.toml", "package.json", "go.mod", "pyproject.toml",
            "Cargo.lock", "package-lock.json", "yarn.lock",
        ])
        .current_dir(&path)
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();

    for line in &lines {
        let parts: Vec<&str> = line.splitn(4, '|').collect();
        if parts.len() < 4 { continue; }
        let short = parts[1];
        let date = parts[2].trim();
        let msg = parts[3];
        let tag = get_change_type(msg);
        println!("  {} {:8}  {}  {}", tag, short, date, msg);
    }

    Ok(())
}
```

### Change type classification

Heuristically classify each commit by message:

```rust
fn get_change_type(msg: &str) -> &'static str {
    let lower = msg.to_lowercase();
    if lower.contains("add") || lower.contains("creat") || lower.contains("new") {
        "ADD"
    } else if lower.contains("remov") || lower.contains("delet") || lower.contains("drop") {
        "DEL"
    } else if lower.contains("updat") || lower.contains("chang") || lower.contains("fix")
        || lower.contains("modif") || lower.contains("renew") || lower.contains("edit")
    {
        "MOD"
    } else {
        "UPD"
    }
}
```

### Paths to track

For license history, track these files:
- **License files**: `LICENSE`, `LICENSE.txt`, `LICENSE.md`, `COPYING`
- **Package manifests**: `Cargo.toml`, `package.json`, `go.mod`, `pyproject.toml`
- **Lock files**: `Cargo.lock`, `package-lock.json`, `yarn.lock`

These are the files where license-relevant changes (adding/updating/changing a dependency, updating the project license) will appear.

### Limitations

- **Only shows commits touching these exact paths** — a license change in a dependency brought in via an indirect manifest change won't appear
- **Message-based classification is heuristic** — "fix typo in LICENSE" will be classified as MOD, not ADD
- **Requires git** — not suitable for non-git projects
