---
name: terminal-side-by-side-comparison
description: Pattern for rendering two comparable items side-by-side in a terminal with row-by-row comparison, key differences, and compatibility assessment
source: auto-skill
extracted_at: '2026-06-06T11:59:35.112Z'
---

## Terminal side-by-side comparison

When you need to show a user how two things differ (licenses, products, configurations, versions), render them in parallel columns with row-by-row comparison, key differences summary, and an overall verdict.

### Core layout

```
═══════════════════════════════════════════════════════
  ⚖️  Item A  vs  Item B
═══════════════════════════════════════════════════════

  Item A (Category)              Item B (Category)
  ─────────────────────────────────────────────────────
  Commercial use                 ✓ Yes                      ✓ Yes
  Modification                   ✓ Yes                      ✓ Yes
  Distribution                   ✓ Yes                      ✓ No
  Sublicense                     ✓ Yes                      ✓ No
  Patent grant                   ✓ Yes                      ✗ No
  ─────────────────────────────────────────────────────
  Include notice                 ✓ Yes                      ✓ Yes
  Disclose source                ✗ No                       ✓ Yes
  State changes                  ✗ No                       ✓ Yes
  Same license                   ✗ No                       ✓ Yes
  Network disclosure              ✗ No                       ✓ Yes
  ─────────────────────────────────────────────────────

  Key differences:
  • Item A is permissive, Item B is copyleft
  • Item B requires source disclosure, Item A does not
  • Item B requires same-license distribution

  Compatibility: ⚠️  These licenses may conflict
```

### Step 1: Define comparison metadata

For each item, extract a structured set of attributes for comparison:

```rust
struct ItemDetail {
    name: String,
    category: String,
    attributes: Vec<Attribute>,
}

struct Attribute {
    name: &'static str,
    value: bool,
    group: AttributeGroup, // "allows", "requires", "forbids"
}

enum AttributeGroup { Allows, Requires, Forbids }
```

**Why structured attributes:** A flat list of booleans is easy to compare row-by-row. Grouping them (allows/requires/forbids) lets you add section separators in the display.

### Step 2: Row-by-row comparison function

Render each row with checkmarks/crosses for both items:

```rust
fn compare_row(label: &str, has_a: bool, has_b: bool) {
    let icon_a = if has_a { "✓".green() } else { "✗".red() };
    let icon_b = if has_b { "✓".green() } else { "✗".red() };
    let text_a = format!("{} {}", icon_a, if has_a { "Yes" } else { "No" });
    let text_b = format!("{} {}", icon_b, if has_b { "Yes" } else { "No" });
    println!("  {:20}  {:35}  {}", label, text_a, text_b);
}
```

**Column widths:**
- Label column: left-aligned, ~20 chars
- Item A column: ~35 chars — enough for `✓ Yes` or a short reason
- Item B column: remaining space — for `✓ Yes` or a short reason

**Why hardcoded widths instead of dynamic:** Dynamic width calculation adds complexity (measuring, padding). Fixed widths are simpler and predictable for the user.

### Step 3: Section separators

Group related attributes under visual separators:

```rust
println!("  {}", "─".repeat(70).dimmed());
// ... rows for "allows" group ...
println!("  {}", "─".repeat(70).dimmed());
// ... rows for "requires" group ...
println!("  {}", "─".repeat(70).dimmed());
// ... rows for "forbids" group ...
```

**Why dimmed separators:** The `─` character (box-drawing) with `.dimmed()` creates a visual grouping without being visually noisy. `colored::Colorize` is required for `.dimmed()`.

### Step 4: Key differences extraction

After comparing all attributes row-by-row, compute a summary of meaningful differences:

```rust
fn compute_differences(item_a: &[Attribute], item_b: &[Attribute]) -> Vec<String> {
    let mut diffs = Vec::new();
    for (attr_a, attr_b) in item_a.iter().zip(item_b.iter()) {
        if attr_a.value != attr_b.value {
            let (winner, loser) = if attr_a.value { (&item_a, &item_b) } else { (&item_b, &item_a) };
            diffs.push(format!(
                "• {} has '{}', {} does not",
                winner.name, attr_a.name, loser.name
            ));
        }
    }
    diffs
}
```

**Display with color:**

```rust
println!("  {}:", "Key differences".bold());
if diffs.is_empty() {
    println!("  {}", "These items are functionally very similar".green());
} else {
    for d in &diffs {
        println!("  {}", d.yellow());
    }
}
```

**Why highlight differences separately:** Row-by-row scanning is good for detail, but a summary list of differences gives the user the "headline" answer at a glance.

### Step 5: Overall verdict

Provide a one-line verdict about compatibility:

```rust
fn compute_compatibility(item_a: &ItemDetail, item_b: &ItemDetail) -> (&str, &str) {
    if both_permissive() {
        ("✅", "These items are fully compatible — no conflicts")
    } else if one_permissive_one_restrictive() {
        ("⚠️", "Generally compatible — the permissive item can be combined with the restrictive one")
    } else if both_restrictive_but_same_family() {
        ("⚠️", "Both are restrictive but from the same family — may be compatible")
    } else {
        ("❌", "Both are strongly restrictive — combining them is problematic")
    }
}

let (icon, verdict) = compute_compatibility(&info1, &info2);
println!("  {}: {} {}", "Compatibility".bold(), icon, verdict);
```

### When to use this pattern

- **License comparison**: Show two licenses side by side (as in `slicense compare`)
- **Version comparison**: Compare feature sets of two versions
- **Product comparison**: Evaluate alternatives with shared criteria
- **Configuration diff**: Show two config states with a structured schema
- **Plan comparison**: Before/after for proposed changes

### When NOT to use this pattern

- **Free-text comparison**: Items with unstructured descriptions (use `diff` instead)
- **Many items (> 10)**: Side-by-side doesn't scale beyond 2 items; use a table
- **Numeric comparisons**: Use a table with sorted rows instead
- **Deep hierarchical comparison**: Use a tree diff (like `diff --recursive`)
