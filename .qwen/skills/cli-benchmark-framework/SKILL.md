---
name: cli-benchmark-framework
description: Adding a benchmark subcommand to a Rust CLI — warmup, multi-iteration, statistical aggregation (avg/min/max/median/deps-per-sec), JSON + human output
source: auto-skill
extracted_at: '2026-06-06T09:44:36.099Z'
---

## Adding a `bench` subcommand for CLI performance benchmarking

When a CLI does expensive operations (network calls, dependency resolution, file scanning), add a `bench` subcommand with warmup, configurable iterations, and statistical output.

### Step 1: Design the CLI interface

```rust
/// Run performance benchmark
Bench {
    /// Path to the project directory
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Number of iterations
    #[arg(short, long, default_value = "3")]
    iterations: usize,
},
```

**Default iterations = 3** — this gives enough data points for statistics without being too slow. Users can override with `-n 10` for more accurate results.

### Step 2: Core benchmark loop

```rust
pub async fn run(path: PathBuf, iterations: usize) -> Result<()> {
    if iterations < 1 {
        anyhow::bail!("Iterations must be at least 1");
    }

    let mut timings: Vec<std::time::Duration> = Vec::with_capacity(iterations);
    let mut dep_counts: Vec<usize> = Vec::with_capacity(iterations);

    // Warmup (not counted in results)
    {
        let mut detector = LicenseDetector::new()?;
        let _ = detector.detect(&path).await;
        println!("  {} Warmup complete", "✓".dimmed());
    }

    for i in 0..iterations {
        let start = Instant::now();
        let mut detector = LicenseDetector::new()?;
        let project = detector.detect(&path).await?;
        let elapsed = start.elapsed();

        timings.push(elapsed);
        dep_counts.push(project.dependencies.len());
    }
    // ... calculate stats ...
}
```

**Why warmup:** The first run (cold cache, DNS resolution, connection establishment) is often an outlier. Running it once without recording warms up caches and network connections so the measured iterations reflect steady-state performance.

### Step 3: Statistical aggregation

```rust
let total: std::time::Duration = timings.iter().sum();
let avg = total / iterations as u32;
let min = timings.iter().cloned().min().unwrap_or_default();
let max = timings.iter().cloned().max().unwrap_or_default();
let avg_deps = dep_counts.iter().sum::<usize>() / dep_counts.len();
let deps_per_sec = if avg.as_secs_f64() > 0.0 {
    avg_deps as f64 / avg.as_secs_f64()
} else { 0.0 };

// Median (requires sorting)
let mut sorted = timings.clone();
sorted.sort();
let median = if iterations % 2 == 0 {
    (sorted[iterations / 2 - 1] + sorted[iterations / 2]) / 2
} else {
    sorted[iterations / 2]
};
```

**Why median:** Mean is sensitive to outliers; median gives a better sense of "typical" performance. Show both. `deps_per_second` makes the benchmark comparable across different projects.

### Step 4: JSON output

```rust
#[derive(Serialize)]
struct BenchResult {
    iterations: usize,
    avg_duration_ms: f64,
    min_duration_ms: f64,
    max_duration_ms: f64,
    median_duration_ms: f64,
    total_duration_ms: f64,
    avg_dependencies: usize,
    deps_per_second: f64,
    timings_ms: Vec<f64>,   // full timing series for external analysis
}
```

**Why include the raw `timings_ms` array:** Users can pipe the JSON to external tools for deeper analysis (histograms, percentile calculations, regression detection in CI).

### Step 5: Human output layout

```
═══ Benchmark Results ═══
  Iterations: 5
  Avg:        1.234s  (median: 1.198s)
  Min:        1.102s
  Max:        1.567s
  Total:      6.171s
  Deps/sec:   123.4
  Deps/iter:  152 (avg)
```

**Why show median inline:** Prevents the user from having to mentally compute it. The inline format `Avg: 1.234s (median: 1.198s)` is compact and informative.

### Design principles

1. **Warmup is mandatory, not optional** — always do a throwaway run first
2. **Show progress per iteration** — long benchmarks need feedback: `★ Iteration 5/5: 1.23s (152 deps)`
3. **Iteration count is configurable but has a sensible default** (3)
4. **Support both human and JSON output** — JSON for CI/storage, human for interactive use
5. **Include dependency count** — timing alone is misleading; knowing the workload size gives context
6. **Validate `iterations >= 1`** — guard against user error

### Anti-patterns

- Don't skip warmup to save time — it biases results
- Don't use `Duration` arithmetic without checking `as_secs_f64()` availability (Rust 1.38+)
- Don't print timing info inside the measured loop (print statements add overhead)
- Don't use `Arc<Mutex>` or channel synchronization in the hot path unless the operation itself uses them
