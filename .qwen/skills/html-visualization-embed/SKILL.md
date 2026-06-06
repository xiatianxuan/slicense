---
name: html-visualization-embed
description: Generating self-contained HTML files with embedded CDN JS libraries (vis.js etc.) from Rust — raw-string escaping, node/edge construction, color-coded dependency graphs
source: auto-skill
extracted_at: '2026-06-06T09:16:12.863Z'
---

## Generating self-contained HTML visualizations from Rust CLI

When generating HTML files that include embedded JavaScript from CDN (vis.js, d3.js, Chart.js), there are several non-obvious Rust gotchas and patterns to follow.

### Step 1: Choose the raw-string delimiter carefully

Use `r##"..."##` (double hash) instead of `r#"..."#` (single hash) when the HTML/JS template contains `"#` sequences — which is almost always the case due to CSS color codes like `color: "#f39c12"`.

```rust
// WRONG — `"#f39c12"` contains `"#` which ends the raw string prematurely
format!(r#" ... color: "#f39c12" ... "#, args)

// RIGHT — use double hash so `"#` is not special
format!(r##" ... color: "#f39c12" ... "##, args)
```

**Why:** Rust's `r#"..."#` raw string ends at the first `"#` sequence. CSS hex colors in JavaScript string assignments (e.g., `color: "#e74c3c"`, `"#3498db"`) all contain `"#` and will silently end the raw string, causing confusing `expected ','` or `expected ';'` errors at the next comma.

**How to apply:** Default to `r##"..."##` for any HTML template that contains CSS hex colors (`#xxx`/`#xxxxxx`) in JavaScript string contexts. Also use it when the HTML contains `#id` CSS selectors followed by `"` (e.g., `<div id="legend">` won't trigger this because `#legend"` has `#"` not `"#`).

### Step 2: Escape braces for `format!()` interpolation

The `format!()` macro uses `{field_name}` for interpolation. To produce literal `{` and `}` in the HTML output, double them:

```rust
format!(r##"
    <style>
        .class {{ margin: 0; }}     /* → .class { margin: 0; } */
        #id {{ display: flex; }}    /* → #id { display: flex; } */
    </style>
    <script>
        var obj = {{ key: "value" }};   /* → var obj = { key: "value" }; */
    </script>
"##, ...)
```

**Why:** Template literal `{` becomes `{{` in the format string, and `}` becomes `}}`. This is the standard Rust format! escaping, but with multi-page HTML templates it's easy to miss one. Use a simple double-check: after writing, scan for any un-doubled `{` or `}` that shouldn't be interpolation.

### Step 3: Structure node/edge generation

For vis.js network graphs, build node and edge arrays in Rust, then interpolate them into the HTML template:

```rust
let nodes: Vec<String> = project.dependencies.iter().map(|dep| {
    let color = if is_copyleft { "#e74c3c" } else { "#2ecc71" };
    let size = if is_direct { 25 } else { 18 };
    format!(
        r##"{{ id: "{id}", label: "{label}", title: "{tooltip}", color: "{color}", size: {size}, shape: "dot" }}"##,
        id = escape_js(&dep.name),
        label = escape_js(&dep.name),
        tooltip = format!("{} v{}", dep.name, dep.version),
        color = color,
        size = size,
    )
}).collect::<Vec<_>>();
```

**Why:** Building the array separately and interpolating avoids trying to generate each node inside the large format!() template, which would be a quoting nightmare. The array string is cleanly interpolated with `{nodes}` in the template.

**How to apply:** Always generate data structures (nodes, edges, table rows) as `Vec<String>` outside the format!() call, then interpolate them. This separates data transformation from HTML rendering.

### Step 4: Always escape JavaScript string content

```rust
fn escape_js(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}
```

Apply this to any value interpolated into a JavaScript string context (JSX strings, JSON values in `<script>` blocks).

**Why:** Dependency names can contain characters (quotes, backslashes, newlines from SPDX expressions) that would break JavaScript syntax embedding. This is a security and correctness concern, not just cosmetic.

### Step 5: Full file structure pattern

```rust
pub async fn run(path: PathBuf, output: Option<PathBuf>, open: bool) -> Result<()> {
    // 1. Detect project data
    let project = detector.detect(&path).await?;

    // 2. Generate node/edge arrays
    let nodes = build_nodes(&project);
    let edges = build_edges(&project);

    // 3. Render HTML with format!
    let html = format!(r##"<!DOCTYPE html>..."##, nodes = nodes, edges = edges);

    // 4. Write to file (default: dependency-graph.html in project dir)
    let out_path = output.unwrap_or_else(|| path.join("dependency-graph.html"));
    std::fs::write(&out_path, &html)?;

    // 5. Optionally open in browser
    if open { open::that(&out_path); }

    Ok(())
}
```

### Known alternatives / caveats

- **CDN availability**: Using CDN links (`cdnjs.cloudflare.com`) means the HTML requires internet to render. For offline-capable graphs, bundle the JS as a `const &str` (but vis.js is ~1MB minified, so that's impractical). The `--offline` flag only affects license detection, not graph rendering.
- **vis-network CDN URL**: `https://cdnjs.cloudflare.com/ajax/libs/vis-network/9.1.9/standalone/umd/vis-network.min.js` — this is the stable standalone build (no dependency on vis-data/vis-utils separately).
