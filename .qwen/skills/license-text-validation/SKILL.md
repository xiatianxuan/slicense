---
name: license-text-validation
description: Validate LICENSE file against SPDX canonical text using normalized Jaccard similarity — handles variable copyright fields
source: auto-skill
extracted_at: '2026-06-06T10:54:00.000Z'
---

## License text validation via normalized similarity

Validating a project's LICENSE file against the SPDX canonical text is non-trivial because the file contains variable fields (copyright holder name, year, project name) that differ from the template. A simple string comparison fails. The solution: normalize both texts and compare via Jaccard similarity on line sets.

### Step 1: Find the LICENSE file

Search for common license file names in order of likelihood:

```rust
fn find_license_file(path: &Path) -> Result<PathBuf> {
    let candidates = ["LICENSE", "LICENSE.txt", "LICENSE.md", "LICENCE",
                       "LICENCE.txt", "COPYING", "COPYING.txt", "COPYRIGHT"];
    for name in &candidates {
        let candidate = path.join(name);
        if candidate.exists() {
            return Ok(candidate);
        }
    }
    anyhow::bail!("No LICENSE file found in {}", path.display());
}
```

### Step 2: Detect the project's license type

Try multiple strategies in order of reliability:

1. **Manifest field**: Read `license` from `Cargo.toml` → `package.json` → `pyproject.toml` etc.
2. **Content-based heuristic**: Scan the LICENSE file text for distinctive phrases:
   - `"MIT LICENSE"` or `"PERMISSION IS HEREBY GRANTED"` → MIT
   - `"APACHE LICENSE"` + `"VERSION 2.0"` → Apache-2.0
   - `"GNU GENERAL PUBLIC LICENSE"` + `"VERSION 3"` → GPL-3.0
   - etc.

```rust
fn detect_project_license(path: &Path) -> Result<LicenseType> {
    // Try Cargo.toml license field first
    // Fall back to content-based heuristics
    // Fall back to error
}
```

**Why:** Manifest fields are authoritative when present. Content heuristics catch cases where the manifest lacks a license field.

### Step 3: Get the canonical SPDX template

The canonical text lives in `LicenseGenerator::get_template()` which returns a `&'static str` for each known license type. This function needs to be `pub` to be accessible from command files.

```rust
// In generator.rs — make public
pub fn get_template(license: &LicenseType) -> &'static str {
    match license {
        LicenseType::Mit => MIT_TEMPLATE,
        // ...
    }
}
```

### Step 4: Normalize both texts for comparison

Normalization must strip or transform variable content while preserving the structural text:

```rust
fn normalize_text(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.trim())
        .filter(|l| {
            // Remove copyright lines (they contain variable author/year)
            !l.is_empty()
                && !l.to_uppercase().contains("COPYRIGHT (C)")
                && !l.to_uppercase().contains("COPYRIGHT ©")
                && !l.starts_with("Copyright (c)")
                && !l.starts_with("Copyright (C)")
                && !l.starts_with("SPDX-License-Identifier")
        })
        .map(|l| {
            // Remove template placeholders
            l.replace("{{year}}", "")
                .replace("{{author}}", "")
                .replace("{{project}}", "")
                // Normalize whitespace
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
                .trim()
                .to_string()
        })
        .filter(|l| !l.is_empty())
        .collect()
}
```

**Key insight:** Stripping copyright lines is the most important step — these contain the user-specific data (author name, year) that will never match the template. Lowercasing and collapsing whitespace handles formatting differences.

### Step 5: Compute Jaccard similarity

Compare the two normalized line sets using Jaccard similarity (intersection / union):

```rust
fn compute_similarity(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let set_a: HashSet<&str> = a.iter().map(|s| s.as_str()).collect();
    let set_b: HashSet<&str> = b.iter().map(|s| s.as_str()).collect();
    let intersection = set_a.intersection(&set_b).count();
    let union = set_a.union(&set_b).count();
    if union == 0 { return 0.0; }
    intersection as f64 / union as f64
}
```

**Why Jaccard:** Line-level Jaccard is simple, fast, and robust. Each line is a meaningful unit in legal text. Exact line matches after normalization indicate structural agreement. The single-union set operation handles both line reordering and extra/removed lines gracefully.

### Step 6: Set threshold and report

A threshold of 0.85 (85%) works well — it passes valid files while catching significant deviations:

```rust
let passed = similarity >= 0.85;
if !passed {
    eprintln!("LICENSE file does NOT match SPDX standard ({:.1}%)", similarity * 100.0);
    std::process::exit(1);
}
```

### Common pitfalls

| Issue | Symptom | Fix |
|-------|---------|-----|
| License file has extra preamble | Low similarity despite correct body | Add more candidates to normalization filter |
| Template has format-specific headers (e.g., `==` decorators in MPL) | False negative in comparison | Templates themselves should be the canonical SPDX texts |
| File uses non-ASCII characters | Normalized strings differ | Handle with Unicode normalization if needed |
| Custom license detected as "unknown" | Can't find template | Use content heuristics to match known types |

### When to use this approach

- Validating LICENSE files in CI (prevent accidental edits)
- Checking that a project's license file hasn't drifted from canonical form
- OSS compliance audits
- Detecting license file corruption or truncation
