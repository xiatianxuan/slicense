use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;
use std::time::Instant;

pub async fn run(path: PathBuf, iterations: usize) -> Result<()> {
    if iterations < 1 {
        anyhow::bail!("Iterations must be at least 1");
    }

    println!(
        "{} {} {}",
        "🔬".bold(),
        "Running benchmark:".bold(),
        format!("{} iterations with detection", iterations).dimmed()
    );
    println!();

    let mut timings: Vec<std::time::Duration> = Vec::with_capacity(iterations);
    let mut dep_counts: Vec<usize> = Vec::with_capacity(iterations);

    // Warmup run (不计入结果)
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

        println!(
            "  {} Iteration {}/{}: {:?} ({} deps)",
            if i == iterations - 1 { "★" } else { "·" },
            i + 1,
            iterations,
            elapsed,
            project.dependencies.len()
        );
    }

    // Calculate statistics
    let total: std::time::Duration = timings.iter().sum();
    let avg = total / iterations as u32;
    let min = timings.iter().cloned().min().unwrap_or_default();
    let max = timings.iter().cloned().max().unwrap_or_default();
    let avg_deps = dep_counts.iter().sum::<usize>() / dep_counts.len();
    let deps_per_sec = if avg.as_secs_f64() > 0.0 {
        avg_deps as f64 / avg.as_secs_f64()
    } else {
        0.0
    };

    // Median
    let mut sorted = timings.clone();
    sorted.sort();
    let median = if iterations % 2 == 0 {
        (sorted[iterations / 2 - 1] + sorted[iterations / 2]) / 2
    } else {
        sorted[iterations / 2]
    };

    if matches!(output::format(), output::OutputFormat::Json) {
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
            timings_ms: Vec<f64>,
        }
        output::json(&BenchResult {
            iterations,
            avg_duration_ms: avg.as_secs_f64() * 1000.0,
            min_duration_ms: min.as_secs_f64() * 1000.0,
            max_duration_ms: max.as_secs_f64() * 1000.0,
            median_duration_ms: median.as_secs_f64() * 1000.0,
            total_duration_ms: total.as_secs_f64() * 1000.0,
            avg_dependencies: avg_deps,
            deps_per_second: deps_per_sec,
            timings_ms: timings.iter().map(|t| t.as_secs_f64() * 1000.0).collect(),
        });
    } else {
        println!();
        println!("{}", "═══ Benchmark Results ═══".bold());
        println!("  Iterations: {}", iterations);
        println!("  Avg:        {:?}  {}", avg, format!("(median: {:?})", median).dimmed());
        println!("  Min:        {:?}", min);
        println!("  Max:        {:?}", max);
        println!("  Total:      {:?}", total);
        println!("  Deps/sec:   {:.1}", deps_per_sec);
        println!(
            "  Deps/iter:  {} (avg)",
            avg_deps.to_string().cyan()
        );
    }

    Ok(())
}
