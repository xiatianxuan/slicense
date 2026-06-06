---
name: multi-project-manifest-scanning
description: Scanning a directory tree for multiple project manifests (Cargo.toml, package.json, go.mod, etc.), merging dependency data across sub-projects into a unified report
source: auto-skill
extracted_at: '2026-06-06T10:00:00.449Z'
---

## Multi-project manifest scanning (monorepo merge)

When a CLI operates on a monorepo containing multiple language ecosystems, scanning the directory tree for manifest files and merging dependency data requires careful filtering and deduplication.

### Step 1: Define which files are manifests

```rust
fn find_sub_projects(root: &Path) -> Result<Vec<PathBuf>> {
    let mut projects = Vec::new();

    for entry in WalkDir::new(root)
        .max_depth(3)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !name.starts_with('.') && name != "node_modules" && name != "target"
                && name != "vendor" && name != ".git"
        })
    {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }

        let is_manifest = matches!(
            entry.file_name().to_string_lossy().as_ref(),
            "Cargo.toml" | "package.json" | "go.mod" | "pyproject.toml"
                | "pom.xml" | "build.gradle" | "Gemfile" | "pubspec.yaml"
        );

        if is_manifest {
            if let Some(parent) = entry.path().parent() {
                if !projects.contains(&parent.to_path_buf()) {
                    projects.push(parent.to_path_buf());
                }
            }
        }
    }

    projects.sort();
    Ok(projects)
}
```

**Why `max_depth(3)`:** Most monorepos have a flat or 2-level structure (`packages/*/Cargo.toml`, `services/*/package.json`). Depth 3 catches the common patterns without being too slow. Increase to 4-5 for deeply nested repos.

**Why `filter_entry` with excluded dirs:** Scanning `node_modules` or `target` would find thousands of manifest files (each dependency has its own). The performance cost is massive and the results aren't useful. Always filter out dependency directories.

**Why deduplicate with `!projects.contains()`:** A directory might have both `Cargo.toml` and `Cargo.lock` — the `Cargo.toml` is the manifest. Without dedup, the same project would be scanned twice.

### Step 2: Detect each sub-project

```rust
let mut merged_deps: HashMap<String, MergedDep> = HashMap::new();
let mut sub_project_licenses: Vec<SubProjectInfo> = Vec::new();

for (i, sub_path) in sub_projects.iter().enumerate() {
    print!("  [{}/{}] {} ... ", i + 1, total, rel.display());

    match LicenseDetector::new() {
        Ok(mut detector) => match detector.detect(sub_path).await {
            Ok(project) => {
                println!("✓");
                sub_project_licenses.push(SubProjectInfo {
                    name: project.name.clone(),
                    version: project.version.clone(),
                    license: project.license.as_ref().map(|l| l.to_string()),
                    path: rel.display().to_string(),
                    dep_count: project.dependencies.len(),
                });
                for dep in project.dependencies {
                    let entry = merged_deps.entry(dep.name.clone())
                        .or_insert(MergedDep { /* ... */ });
                    entry.versions.push_unique(dep.version);
                    entry.licenses.push_unique(lic_str);
                    // ... track which sub-projects this dep appears in
                }
            }
            Err(e) => println!("✗ {}", e),
        },
        Err(e) => println!("✗ {}", e),
    }
}
```

**Key design decisions:**
- **Progress output**: `[{i}/{total}] path ... ✓/✗` — essential feedback for slow monorepos (scanning can take minutes).
- **Continue on error, don't bail**: One broken sub-project shouldn't block the entire merge. Log the error and move on.
- **Store relative paths**: `sub_path.strip_prefix(root)` gives readable output and stable keys.

### Step 3: The merged dependency model

```rust
struct MergedDep {
    name: String,
    versions: Vec<String>,       // Different versions across sub-projects
    licenses: Vec<String>,       // May disagree across sub-projects
    is_direct_anywhere: bool,    // Direct in at least one sub-project
    found_in: Vec<String>,       // Sub-project names this appears in
}
```

**Why track `found_in`:** A dependency shared by 10 of 20 sub-projects is a higher-priority concern than one used by only 1. This lets the report highlight broadly-used packages vs. one-off dependencies.

**Why `versions: Vec` (not a single version):** The same package can appear at different versions in different sub-projects — this is a version conflict that the merge report should surface.

### Step 4: Report format

**Human output:**
```
════════════════════════════════════
  Merge Report — 5 sub-projects, 142 unique deps
════════════════════════════════════

Sub-projects:
  frontend v2.1.0 [MIT] — 42 deps  (packages/frontend)
  backend v1.4.2 [Apache-2.0] — 83 deps  (services/api)
  shared v0.3.1 [MIT] — 17 deps  (packages/shared)

Dependencies (merged):
  ⚠ serde          MIT             [transitive]
  · tokio          MIT             [direct]
  ...
```

**JSON output:**
```json
{
  "sub_projects": [
    { "name": "frontend", "version": "2.1.0", "license": "MIT", "path": "packages/frontend", "dep_count": 42 }
  ],
  "dependencies": [
    { "name": "serde", "versions": ["1.0.0"], "licenses": ["MIT"], "is_direct_anywhere": false, "found_in": ["backend"] }
  ],
  "total_projects": 5,
  "total_unique_deps": 142
}
```

### Filtering: what NOT to scan

Always exclude these directories at the `filter_entry` level (before any file-extension checks):

| Directory | Reason |
|-----------|--------|
| `.git` | Bloated, contains no manifests |
| `node_modules` | Thousands of package.json files (one per dep) |
| `target` | Cargo build artifacts |
| `vendor` | Go vendored deps |
| `.next` / `.nuxt` / `dist` / `build` | Build output directories |
| Any directory starting with `.` | Hidden dirs are rarely project roots |

### Performance considerations

- **3-depth scan with filter_entry**: For a 50-package monorepo, expect ~500-1000 directory entries inspected, ~50-80 manifest files found. This completes in < 100ms.
- **Per-project detection**: This is the bottleneck (network calls for license lookup). Progress output is essential.
- **Parallelism**: For large monorepos (>20 sub-projects), consider using `tokio::join_all` to detect sub-projects concurrently.

### Anti-patterns

- Don't scan for ALL manifest types if you only need one ecosystem — filter at the `is_manifest` check
- Don't skip deduplication (`!projects.contains()`) — you'll double-scan the same project
- Don't bail on the first detection failure — log and continue
- Don't forget to `sort()` the project list — deterministic output is important for CI comparison
