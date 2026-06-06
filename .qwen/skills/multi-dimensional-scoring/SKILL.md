---
name: multi-dimensional-scoring
description: Pattern for aggregating multiple weighted metrics into a composite health/quality score with letter grades and visual bar chart
source: auto-skill
extracted_at: '2026-06-06T11:59:34.351Z'
---

## Multi-dimensional scoring pattern

When you need to evaluate something across multiple aspects and produce a single composite score (e.g., health, quality, risk), use a weighted-dimension approach with letter grades and visual feedback.

### Core algorithm

```
Total score = Σ(dimension_score_i) for i dimensions
Grade = letter_grade(total_score)
```

Each dimension has a max weight. The actual score = weight × achievement_ratio.

### Step 1: Define dimensions and weights

```rust
// Each dimension contributes at most `weight` points to the total
// Sum of all weights = 100 (for a 0-100 scale)
let permissive_weight = 40;   // Most important — permissive = less legal risk
let coverage_weight = 30;     // How many items have data
let safety_weight = 15;       // Absence of dangerous items
let simplicity_weight = 10;   // Diversity management overhead
let bonus_weight = 5;         // Additional positive signal
```

**Why 0-100 scale:** Universal, intuitive, and maps easily to letter grades (like GPA). The user immediately understands what "87" means.

**Why distribute across 5 dimensions:** Too few dimensions (< 3) is coarse; too many (> 8) is noisy. 5 dimensions gives enough granularity without overwhelming.

### Step 2: Compute each dimension score

```rust
// Dimension 1: Permissive ratio (up to 40 pts)
let permissive_count = items.iter()
    .filter(|i| i.is_permissive())
    .count();
let permissive_score = (permissive_count as f64 / total as f64 * 40.0) as u32;

// Dimension 2: Coverage (up to 30 pts) — how many items have data
let covered = items.iter().filter(|i| i.has_data()).count();
let coverage_score = (covered as f64 / total as f64 * 30.0) as u32;

// Dimension 3: Safety (up to 15 pts) — penalize dangerous items
let dangerous_count = items.iter().filter(|i| i.is_dangerous()).count();
let safety_score = if dangerous_count == 0 {
    15
} else if dangerous_count <= 2 {
    8
} else if dangerous_count <= 5 {
    4
} else {
    0
};

// Dimension 4: Simplicity (up to 10 pts) — fewer unique categories = easier management
let unique_count = count_unique_categories(&items);
let simplicity_score = match unique_count {
    1 => 10,
    2 => 9,
    3..=5 => 7,
    6..=8 => 5,
    _ => 2,
};

// Dimension 5: Bonus (up to 5 pts) — additional positive signal
let bonus_score = if has_no_high_risk_item { 5 } else { 0 };

let total_score = permissive_score + coverage_score + safety_score
    + simplicity_score + bonus_score;
```

### Step 3: Letter grade mapping

Map the 0-100 score to a standard letter grade with +/- distinctions:

```rust
fn get_grade(score: u32) -> &'static str {
    match score {
        97..=100 => "A+",
        93..=96  => "A",
        90..=92  => "A-",
        87..=89  => "B+",
        83..=86  => "B",
        80..=82  => "B-",
        77..=79  => "C+",
        73..=76  => "C",
        70..=72  => "C-",
        60..=69  => "D",
        _        => "F",
    }
}
```

**Why this specific mapping:** Matches standard academic grading. A (90+) = excellent, B (80-89) = good, C (70-79) = fair, D (60-69) = poor, F (<60) = failing. The +/− distinctions provide nuance within each band.

### Step 4: Visual bar chart

Render a horizontal bar proportional to the score:

```rust
fn score_bar(score: usize, width: usize) -> String {
    let filled = score * width / 100;
    let empty = width - filled;
    let color = if score >= 90 {
        "█".green()
    } else if score >= 70 {
        "█".yellow()
    } else {
        "█".red()
    };
    format!("  [{}{}]",
        color.to_string().repeat(filled),
        "░".dimmed().to_string().repeat(empty))
}

// Usage:
println!("  {}", score_bar(total_score, 30));
// Prints: [███████████████████░░░░░░░]  (sized to terminal-friendly width)
```

**Why 30 chars width:** Terminal is ~80 chars. 30 chars bar + labels + score = ~70 chars total, fitting most terminals without wrapping.

### Step 5: Dimension breakdown display

```rust
fn print_dimension(name: &str, score: u32, max: u32) {
    let pct = score as f64 / max as f64 * 100.0;
    let flag = if pct >= 90.0 {
        ""
    } else if pct >= 70.0 {
        " (ok)".yellow().to_string()
    } else {
        " (low)".red().to_string()
    };
    println!("    {:25} {:2}/{:<2}  ({:.0}%){}",
        name, score, max, pct, flag);
}

// Output:
// Permissive ratio       36/40  (90%)
// License coverage       28/30  (93%)
// Copyleft safety        15/15  (100%)
// License simplicity      7/10  (70%) (ok)
// Risk (no AGPL)          5/5   (100%)
```

**Why show raw scores + percentages:** The raw score (`28/30`) shows absolute contribution. The percentage shows relative achievement within that dimension. The flag (`(ok)` / `(low)`) draws attention to weak spots.

### When to use this pattern

- **Health checks**: Code quality, license health, security posture
- **Risk assessments**: Supply chain risk, vendor risk
- **Quality scores**: Documentation completeness, test coverage
- **Compliance scores**: Regulatory adherence, policy compliance
- **Any evaluation that combines multiple heterogeneous signals**

### When NOT to use this pattern

- **Binary pass/fail checks**: If a single criterion determines the outcome, don't mask it with averaging
- **High-stakes decisions**: Composite scores can hide critical failures behind good scores elsewhere
- **Small datasets (< 5 items)**: Statistical significance is too low; show raw data instead

### Customization options

| Parameter | Typical range | Notes |
|-----------|--------------|-------|
| Number of dimensions | 3–8 | Fewer = coarse, more = noisy |
| Weight per dimension | 5–50 | Sum to 100 |
| Grade thresholds | Vary by domain | Adjust for stricter/looser grading |
| Bar chart width | 20–50 | Wider = more precision, narrower = fits small terminals |
| Color thresholds | 70/90 or 60/80 | Adjust sensitivity of color warnings |
