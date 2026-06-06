---
name: adding-export-formats
description: Adding --format flags with string matching to existing CLI commands — the tree --format mermaid/dot pattern
source: auto-skill
extracted_at: '2026-06-06T08:12:36.447Z'
---

## Adding `--format` export options to existing commands

When an existing command (like `tree`, `badge`) already produces output, you can add a `--format` flag to support new output modes without changing the default behavior.

### Step 1: Add the flag to the command variant

In `src/cli/mod.rs`, add a `--format` field with a sensible default to the existing command:

```rust
Tree {
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Output format: tree, mermaid, dot
    #[arg(long, default_value = "tree")]
    format: String,
},
```

**Why:** Using `String` (not an enum) with `default_value` keeps the CLI definition simple. Validation happens in the cmd file. The default preserves backward compatibility.

### Step 2: Add the export methods to the core module

In the core/utility file (e.g., `src/tree.rs`), add new public methods for each format:

```rust
pub fn visualize_mermaid(project: &ProjectInfo) -> String { ... }
pub fn visualize_graphviz(project: &ProjectInfo) -> String { ... }
pub fn print_tree_mermaid(project: &ProjectInfo) { ... }
pub fn print_tree_dot(project: &ProjectInfo) { ... }
```

**Why:** Each format gets its own method. Don't cram all formats into one function with branches — that leads to spaghetti. Separate methods are testable independently.

**How to apply:** For any visualization/export command, add a `visualize_<format>()` method that returns a `String`, and a `print_<format>()` wrapper that prints it. This lets callers choose whether to capture or print.

### Step 3: Match on the format string in the cmd file

```rust
match format.as_str() {
    "tree" if group_by_license => TreeVisualizer::print_tree_grouped(&project),
    "tree" => TreeVisualizer::print_tree(&project),
    "mermaid" => TreeVisualizer::print_tree_mermaid(&project),
    "dot" | "graphviz" => TreeVisualizer::print_tree_dot(&project),
    _ => bail!("Unknown format '{}'. Use: tree, grouped, mermaid, dot", format),
}
```

**Why:** `bail!` with a helpful message telling the user what formats are available. String matching is more flexible than an enum — you can add aliases (`"dot" | "graphviz"`) easily.

### Step 4: Update the match arm signature

In `cli/mod.rs` `run()`, pass the new field:

```rust
Commands::Tree { path, group_by_license, format } => tree_cmd::run(path, group_by_license, format).await,
```

### Badge output format pattern

The `badge` command uses a different format pattern — controlling the output wrapper, not the content:

```rust
fn print_badge(url: &str, label: &str, format: &str) {
    match format {
        "markdown" => println!("[![{}]({})]({})", label, url, url),
        "html" => println!(r#"<img src="{}" alt="{}">"#, url, label),
        _ => println!("{}", url),  // "url" or plain
    }
}
```

**Why:** Users want badges in different wrappers depending on context — markdown for README, HTML for websites, raw URL for scripts. The default should be `markdown` since README embedding is the most common use case.

### Mermaid.js specifics

For Mermaid output, follow this template:

```rust
let mut output = String::from("```mermaid\ngraph TD\n");
output.push_str(&format!("    ID[\"label\"]\n"));
output.push_str(&format!("    PARENT --> CHILD\n"));
output.push_str("```\n");
```

- Wrap in ` ```mermaid ` code fences for direct Markdown embedding
- Use `graph TD` (top-down) for dependency trees
- Escape `"` → `\"`, `<` → `&lt;`, `>` → `&gt;` in labels
- Use underscores/hyphens only in node IDs
- Only show direct dependencies (transitive deps make the graph unreadable)

### Graphviz specifics

```rust
let mut output = String::from("digraph G {\n");
output.push_str("    rankdir=LR;\n");      // left-to-right
output.push_str("    node [shape=box, style=rounded];\n");
output.push_str(&format!("    id [label=\"...\"];\n"));
output.push_str(&format!("    a -> b [style=dashed];\n"));  // dashed for transitive
output.push_str("}\n");
```

### Key files modified (checklist)

- `src/<core_module>.rs` — add `visualize_<format>()` + `print_<format>()` methods
- `src/cli/<name>_cmd.rs` — accept `format: String`, match on it
- `src/cli/mod.rs` — add `--format` flag to command variant, update match arm
