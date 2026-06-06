---
name: dependency-based-license-recommendation
description: Analyze dependency license distribution to recommend the best project license using scoring and compatibility rules
source: auto-skill
extracted_at: '2026-06-06T11:40:26.651Z'
---

## Dependency-based license recommendation engine

When starting a new project or evaluating an existing one, choosing the right project license requires considering the licenses of all dependencies. A scoring-based recommendation engine can automate this by analyzing the dependency license distribution and applying compatibility rules.

### Core algorithm

```
1. Scan all dependencies and their licenses
2. Count occurrences of each license type
3. Identify the dominant license (most common)
4. Score candidate project licenses based on:
   a. Compatibility with the dominant license
   b. Coverage (how many deps are compatible)
   c. Copyleft constraints
5. Return ranked suggestions with confidence
```

### Step 1: Gather dependency license distribution

```rust
let mut counts: HashMap<String, usize> = HashMap::new();
let mut copyleft_count = 0usize;
let mut unknown_count = 0usize;

for dep in &project.dependencies {
    let lic = dep.license.as_ref()
        .map(|l| l.to_string())
        .unwrap_or_else(|| "UNKNOWN".to_string());
    *counts.entry(lic.clone()).or_insert(0) += 1;

    if dep.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false) {
        copyleft_count += 1;
    }
    if lic == "UNKNOWN" {
        unknown_count += 1;
    }
}

// Sort by frequency (most common first)
let mut sorted: Vec<_> = counts.into_iter().collect();
sorted.sort_by(|a, b| b.1.cmp(&a.1));
let primary = &sorted[0].0;           // most common license
let primary_ratio = sorted[0].1 as f64 / total as f64;
```

### Step 2: Scored candidate generation

Generate candidates scored 0.0–1.0 based on heuristic rules. The rules encode real-world license compatibility knowledge:

```rust
fn suggest_license(
    primary: &str,           // most common dependency license
    primary_ratio: f64,       // how dominant it is (0.0–1.0)
    _copyleft_count: usize,   // for warnings
    _unknown_count: usize,    // for warnings
) -> Vec<Candidate> {
    let primary_lt = LicenseType::from_str(primary);
    let mut candidates = Vec::new();

    if primary_lt.is_copyleft() {
        // The dominant dep is copyleft — project must also use copyleft
        candidates.push(Candidate { license: "GPL-3.0", score: 0.9,
            reason: "Deps are copyleft — you need a copyleft project license" });
        candidates.push(Candidate { license: "Apache-2.0", score: 0.3,
            reason: "Not recommended — may conflict with copyleft deps" });
    } else {
        // Dominant dep is permissive
        if primary is MIT/ISC/BSD {
            candidates.push(Candidate { license: "MIT", score: 0.95,
                reason: "X% of deps are MIT/ISC/BSD — natural choice" });
            candidates.push(Candidate { license: "Apache-2.0", score: 0.85,
                reason: "Adds patent protection — good for enterprise" });
            candidates.push(Candidate { license: "BSD-3-Clause", score: 0.75,
                reason: "Permissive and widely compatible" });
        } else if primary is Apache-2.0 {
            candidates.push(Candidate { license: "Apache-2.0", score: 0.95,
                reason: "Match your dominant dependency" });
            candidates.push(Candidate { license: "MIT", score: 0.85,
                reason: "Simpler, widely adopted" });
        } else {
            candidates.push(Candidate { license: "MIT", score: 0.80,
                reason: "Most permissive and widely adopted" });
            candidates.push(Candidate { license: "Apache-2.0", score: 0.75,
                reason: "Permissive with patent protection" });
        }
    }

    candidates.sort_by(|a, b| b.score.partial_cmp(&a.score));
    candidates
}
```

**Scoring rationale:**
- **0.95–1.0**: Perfect match with dominant dependency license
- **0.85–0.94**: Excellent compatibility, widely adopted alternative
- **0.70–0.84**: Good alternative, slightly less compatible
- **0.30–0.60**: Viable but has caveats (e.g., copyleft mismatch)
- **< 0.30**: Poor fit, included only for completeness

### Step 3: Confidence classification

Map the top score to a human-readable confidence level:

```rust
let confidence = if top.score >= 0.85 {
    "high"    // Clear winner
} else if top.score >= 0.6 {
    "medium"  // Viable but not dominant
} else {
    "low"     // Weak recommendation, more analysis needed
};
```

### Step 4: Visual distribution bar chart

Show the dependency distribution with a proportional bar chart for quick scanning:

```rust
for (lic, count) in &sorted {
    let pct = *count as f64 / total as f64 * 100.0;
    let bar_len = (pct / 5.0) as usize;    // 1 char per 5%
    let bar: String = "█".repeat(bar_len);
    println!("  {:18} {:3} ({:5.1}%) {}", lic, count, pct, bar);
}
```

**Why 5% per char:** A terminal is ~80 chars wide. A 40-char bar max gives room for labels and counts. 5% per char means a full bar at 100% = 20 chars, leaving room for text.

### Step 5: Warning indicators

Surface issues that affect recommendation quality:

```rust
// Copyleft violations — the most critical issue
if copyleft_count > 0 {
    println!("  ⚠  {} copyleft dep(s) detected — project license MUST be compatible",
             copyleft_count);
}
// Unknown licenses — reduces confidence
if unknown_count > 0 {
    println!("  ⚠  {} unknown license(s) — resolve for better recommendation",
             unknown_count);
}
```

### When to use this approach

- **New project setup wizard**: Suggest an appropriate license based on the project's ecosystem
- **License onboarding**: When a team is deciding which license to use for a new project
- **Compliance pre-check**: Before choosing a license, check if it will cause dependency conflicts
- **CI recommendation**: Add a `suggest` command to CI that validates the chosen license against actual dependencies

### Limitations

| Issue | Mitigation |
|-------|------------|
| Only considers license type, not version | Add version checks for GPL-2.0 vs GPL-3.0 compatibility |
| Doesn't account for SPDX exceptions | Check `WITH <exception>` expressions |
| No patent or trademark analysis | These are beyond scope — recommend manual legal review |
| Unknown licenses reduce confidence | Prompt user to resolve unknown licenses first |
