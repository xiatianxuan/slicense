use crate::config::SlicenseConfig;
use crate::i18n;
use crate::package_manager;
use anyhow::Result;
use colored::Colorize;
use notify_debouncer_mini::{new_debouncer, DebouncedEventKind};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

pub struct FileWatcher {
    path: PathBuf,
    #[allow(dead_code)]
    config: SlicenseConfig,
}

impl FileWatcher {
    pub fn new(path: PathBuf, config: SlicenseConfig) -> Self {
        Self { path, config }
    }

    pub fn watch(&self) -> Result<()> {
        let (tx, rx) = mpsc::channel();

        let mut debouncer = new_debouncer(Duration::from_secs(2), move |events| {
            if let Ok(events) = events {
                let _ = tx.send(events);
            }
        })?;

        // 监听项目标识文件
        let watch_files = self.get_watch_files();
        for file in &watch_files {
            debouncer
                .watcher()
                .watch(file, notify::RecursiveMode::NonRecursive)?;
        }

        println!(
            "{}",
            format!("{}: {}", i18n::t("watch.watching"), self.path.display())
                .green()
                .bold()
        );
        println!("{}", i18n::t("watch.press_ctrl_c").dimmed());
        println!();

        for file in &watch_files {
            println!("  📄 {}", file.display());
        }
        println!();

        loop {
            match rx.recv() {
                Ok(events) => {
                    for event in &events {
                        if event.kind == DebouncedEventKind::Any {
                            println!(
                                "\n{} {}",
                                format!("🔄 {}:", i18n::t("watch.change_detected")).yellow().bold(),
                                event.path.display()
                            );
                            self.run_check();
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Watch error: {}", e);
                    break;
                }
            }
        }

        Ok(())
    }

    fn run_check(&self) {
        match package_manager::parse_project(&self.path) {
            Ok(project) => {
                let checker = crate::core::CompatibilityChecker::new(false);
                match checker.check(&project) {
                    Ok(report) => {
                        if report.is_compatible && report.warnings.is_empty() {
                            println!("{}", format!("✅ {}", i18n::t("watch.all_compatible")).green());
                        } else {
                            if !report.errors.is_empty() {
                                println!("{}", format!("❌ {}:", i18n::t("check.errors")).red().bold());
                                for err in &report.errors {
                                    println!(
                                        "   ✗ {} ({}) ↔ {} ({})",
                                        err.package1, err.license1, err.package2, err.license2
                                    );
                                }
                            }
                            if !report.warnings.is_empty() {
                                println!("{}", format!("⚠️  {}:", i18n::t("check.warnings")).yellow().bold());
                                for warn in &report.warnings {
                                    println!("   ⚠ {}: {}", warn.package, warn.message);
                                }
                            }
                        }
                    }
                    Err(e) => eprintln!("{}: {}", i18n::t("common.error"), e),
                }
            }
            Err(e) => eprintln!("Parse error: {}", e),
        }
    }

    fn get_watch_files(&self) -> Vec<PathBuf> {
        let candidates = [
            // Cargo (Rust)
            "Cargo.toml",
            "Cargo.lock",
            // npm (Node.js)
            "package.json",
            "package-lock.json",
            "npm-shrinkwrap.json",
            // Go
            "go.mod",
            "go.sum",
            // pip (Python)
            "requirements.txt",
            "pyproject.toml",
            "Pipfile",
            "Pipfile.lock",
            // Maven / Gradle (Java)
            "pom.xml",
            "build.gradle",
            "build.gradle.kts",
            // NuGet (.NET)
            "packages.config",
            // Ruby
            "Gemfile",
            "Gemfile.lock",
            // Dart / Flutter
            "pubspec.yaml",
            "pubspec.lock",
        ];

        candidates
            .iter()
            .map(|name| self.path.join(name))
            .filter(|p| p.exists())
            .collect()
    }
}
