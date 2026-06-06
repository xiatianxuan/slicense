---
name: multi-strategy-resource-download
description: Downloading external files (LICENSE, metadata, etc.) with multiple fallback strategies — repo URL, ecosystem-specific endpoints, name-based guessing
source: auto-skill
extracted_at: '2026-06-06T09:44:36.099Z'
---

## Multi-strategy external resource download (with fallback)

When a CLI needs to download files from external sources (LICENSE text, metadata, config files), use a multi-strategy approach with fallback. This maximizes success rate across different ecosystems and repository hosts without requiring upfront knowledge of the exact URL.

### Architecture

```
fetch_license(name, version, repository, ecosystem)
  ├── Strategy 1: From repository URL (if known)
  │   ├── GitHub → raw.githubusercontent.com/<owner>/<repo>/<branch>/<filename>
  │   ├── GitLab → gitlab.com/<owner>/<repo>/-/raw/<branch>/<filename>
  │   └── Try multiple filenames (LICENSE, LICENSE.md, LICENSE.txt, COPYING...)
  ├── Strategy 2: Ecosystem-specific endpoint
  │   ├── Go → proxy.golang.org/<module>/@v/<version>/LICENSE
  │   └── [Cargo → crates.io API, npm → registry.npmjs.org, etc.]
  └── Strategy 3: Name-based guessing
      └── raw.githubusercontent.com/<name>/<name>/main/LICENSE
```

### Step 1: Define the top-level orchestrator

Create an `async fn fetch_<resource>()` that tries each strategy and returns on first success:

```rust
async fn fetch_license(
    http: &reqwest::Client,
    name: &str,
    version: &str,
    repository: &Option<String>,
    ecosystem: &ProjectType,
) -> Option<String> {
    // Strategy 1: Repository URL → raw content
    if let Some(repo_url) = repository {
        if let Ok(content) = try_fetch_from_repo(http, repo_url).await {
            if !content.is_empty() {
                return Some(content);
            }
        }
    }

    // Strategy 2: Ecosystem-specific endpoint
    if ecosystem == ProjectType::Go || name.contains("github.com/") {
        if let Ok(content) = fetch_go_license(http, name, version).await {
            if !content.is_empty() {
                return Some(content);
            }
        }
    }

    // Strategy 3: Guess from package name
    if let Ok(content) = try_guess_raw_url(http, name).await {
        if !content.is_empty() {
            return Some(content);
        }
    }

    None
}
```

**Why:** Each strategy is isolated in its own function. The orchestrator short-circuits on first success. This keeps the code testable and maintainable — you can add new strategies without touching existing ones.

**How to apply:** For any resource download, start with this three-tier structure. The "known URL" strategy should always be first (most reliable), followed by ecosystem-specific endpoints, then guessing.

### Step 2: Strategy 1 — From repository URL

Parse known repository hosts to construct raw content URLs:

```rust
async fn try_fetch_from_repo(http: &reqwest::Client, repo_url: &str) -> Result<String> {
    let base_url = if repo_url.contains("github.com") {
        let path = repo_url.trim_end_matches(".git")
            .split("github.com/").nth(1)?;
        format!("https://raw.githubusercontent.com/{}/main", path)
    } else if repo_url.contains("gitlab.com") {
        format!("{}/-/raw/main", repo_url.trim_end_matches(".git"))
    } else {
        return Err(anyhow::anyhow!("Unsupported host"));
    };

    // Try multiple filenames (common variations)
    for filename in &["LICENSE", "LICENSE.md", "LICENSE.txt",
                      "License.txt", "license.txt", "COPYING"] {
        let url = format!("{}/{}", base_url, filename);
        match http.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => {
                let text = resp.text().await?;
                if !text.is_empty() && text.len() < 500_000 {
                    return Ok(text);
                }
            }
            _ => continue,
        }
    }
    Err(anyhow::anyhow!("No LICENSE file found"))
}
```

**Why:** Different projects use different LICENSE filenames (LICENSE, LICENSE.md, LICENSE.txt, COPYING). Trying them all is cheap (just HEAD requests on error). The 500KB limit prevents DoS from accidentally large raw files.

**How to apply:** Maintain a list of known filename variations. Add project-specific ones as you encounter them. The `base_url` construction is host-specific — add new hosts as needed.

### Step 3: Strategy 2 — Ecosystem-specific endpoints

For Go modules, the proxy.golang.org endpoint is guaranteed to serve LICENSE files:

```rust
async fn fetch_go_license(http: &reqwest::Client, module: &str, version: &str) -> Result<String> {
    let encoded = module.replace('/', "%2F");
    let url = format!("https://proxy.golang.org/{}/{}/LICENSE", encoded, version);
    let resp = http.get(&url).send().await?;
    if resp.status().is_success() {
        let text = resp.text().await?;
        if !text.is_empty() {
            return Ok(text);
        }
    }
    Err(anyhow::anyhow!("Go proxy did not return LICENSE"))
}
```

**Why:** Go's proxy.golang.org serves a `.zip` of each module version, and LICENSE is always present at the root. This is the most reliable strategy for Go modules — no URL parsing needed.

**How to apply:** Add ecosystem-specific endpoints as separate strategy functions. For each, document the URL pattern and whether it's guaranteed (like Go proxy) or best-effort (like npm registry).

### Step 4: Strategy 3 — Name-based guessing

When no repository URL is known, try common URL patterns based on the package name:

```rust
async fn try_guess_raw_url(http: &reqwest::Client, name: &str) -> Result<String> {
    let clean_name = name.trim_start_matches('@');
    let candidates = vec![
        format!("https://raw.githubusercontent.com/{}/{}/main/LICENSE", clean_name, clean_name),
        format!("https://raw.githubusercontent.com/{}/{}/master/LICENSE", clean_name, clean_name),
        format!("https://raw.githubusercontent.com/npm/{}/main/LICENSE", clean_name),
    ];
    for url in &candidates {
        match http.get(url).send().await {
            Ok(resp) if resp.status().is_success() => {
                let text = resp.text().await?;
                if !text.is_empty() && text.len() < 500_000 {
                    return Ok(text);
                }
            }
            _ => continue,
        }
    }
    Err(anyhow::anyhow!("Could not guess URL for {}", name))
}
```

**Why:** Many packages follow a `<owner>/<name>` or `<name>/<name>` pattern on GitHub. npm scoped packages (`@scope/name`) need the `@` stripped. This is a best-effort strategy that works for a surprising number of popular packages.

**How to apply:** This is always the last strategy. Rate-limit it (the HTTP client should have a reasonable timeout). Log failures at debug level since they're expected.

### Checklist

- [ ] Create orchestrator function that tries strategies in order
- [ ] Strategy 1: Parse repository URLs (GitHub, GitLab, add more as needed)
- [ ] Strategy 2: Ecosystem-specific endpoints (at minimum Go proxy)
- [ ] Strategy 3: Name-based guessing (always last, best-effort)
- [ ] Use `reqwest::Client` with timeout (15s) and user-agent
- [ ] Document the strategy priority in the output (so users know why something failed)
- [ ] Support `--json` output with per-file download status
