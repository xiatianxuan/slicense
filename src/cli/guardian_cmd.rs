use crate::core::LicenseDetector;
use anyhow::{Context, Result};
use colored::Colorize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

pub fn run(
    path: PathBuf,
    interval: Option<u64>,
    notify: bool,
    exit_on_change: bool,
) -> Result<()> {
    let interval = interval.unwrap_or(60);
    let sleep_dur = Duration::from_secs(interval);

    println!(
        "{}",
        format!(
            "  {}  Guardian watching {} every {}s (Ctrl+C to stop)",
            "🛡".bold(),
            path.display(),
            interval
        ).bold()
    );
    println!("  {}  {}", "•".dimmed(), "Press Ctrl+C to stop".dimmed());
    println!();

    // 运行时状态
    let previous = Mutex::new(HashMap::<String, String>::new());
    let first_pass = Mutex::new(true);

    // 获取初始状态
    {
        let snapshot = take_snapshot(&path)?;
        let mut prev = previous.lock().unwrap();
        let mut first = first_pass.lock().unwrap();
        *prev = snapshot;
        *first = false;
    }

    loop {
        std::thread::sleep(sleep_dur);

        match take_snapshot(&path) {
            Ok(current) => {
                let mut prev = previous.lock().unwrap();
                let changes = compare_snapshots(&prev, &current);

                if !changes.is_empty() {
                    println!(
                        "  {} {}",
                        "⚡".yellow().bold(),
                        format!("[{}] License changes detected!", chrono::Utc::now().format("%H:%M:%S")).yellow()
                    );
                    for change in &changes {
                        match change.kind.as_str() {
                            "added" => println!("  {} {}  {} [{}] (new)", "⊕".green(), change.package, change.license.green(), change.version),
                            "removed" => println!("  {} {}  {} [{}] (removed)", "⊖".red(), change.package, change.license.red(), change.version),
                            "changed" => println!("  {} {}  {} → {} [{}]", "↻".yellow(), change.package, change.old_license.red(), change.license.green(), change.version),
                            _ => {}
                        }
                    }

                    if notify {
                        notify_os(&changes);
                    }

                    *prev = current;

                    if exit_on_change {
                        println!();
                        println!("  {}  Exiting due to license change (--exit)", "⏹".bold());
                        std::process::exit(1);
                    }
                } else {
                    // 静默运行，不输出
                }
            }
            Err(e) => {
                eprintln!("  {}  Guardian error: {}", "✗".red(), e);
            }
        }
    }
}

#[derive(Debug)]
struct LicenseChange {
    package: String,
    version: String,
    license: String,
    old_license: String,
    kind: String,
}

fn take_snapshot(path: &PathBuf) -> Result<HashMap<String, String>> {
    let rt = tokio::runtime::Runtime::new().context("Failed to create tokio runtime")?;
    rt.block_on(async {
        let mut detector = LicenseDetector::new()?;
        let project = detector.detect(path).await?;
        let mut map = HashMap::new();
        for dep in &project.dependencies {
            let lic = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string());
            map.insert(dep.name.clone(), lic);
        }
        Ok(map)
    })
}

fn compare_snapshots(
    old: &HashMap<String, String>,
    current: &HashMap<String, String>,
) -> Vec<LicenseChange> {
    let mut changes = Vec::new();

    // 检查新增和变更
    for (name, lic) in current {
        match old.get(name) {
            None => {
                changes.push(LicenseChange {
                    package: name.clone(),
                    version: String::new(),
                    license: lic.clone(),
                    old_license: String::new(),
                    kind: "added".to_string(),
                });
            }
            Some(old_lic) if old_lic != lic => {
                changes.push(LicenseChange {
                    package: name.clone(),
                    version: String::new(),
                    license: lic.clone(),
                    old_license: old_lic.clone(),
                    kind: "changed".to_string(),
                });
            }
            _ => {}
        }
    }

    // 检查删除
    for (name, lic) in old {
        if !current.contains_key(name) {
            changes.push(LicenseChange {
                package: name.clone(),
                version: String::new(),
                license: lic.clone(),
                old_license: String::new(),
                kind: "removed".to_string(),
            });
        }
    }

    changes
}

#[cfg(target_os = "windows")]
fn notify_os(changes: &[LicenseChange]) {
    let msg = format!(
        "slicense guardian: {} license change(s) detected",
        changes.len()
    );
    // 使用 PowerShell 弹出系统通知
    let _ = std::process::Command::new("powershell")
        .args([
            "-Command",
            &format!(
                "New-BurntToastNotification -Text \"{}\" -AppLogo C:\\Windows\\System32\\notepad.exe 2>$null; \
                 [System.Windows.MessageBox]::Show('{}', 'slicense Guardian') 2>$null",
                msg.replace('\'', "''"),
                msg.replace('\'', "''"),
            ),
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[cfg(not(target_os = "windows"))]
fn notify_os(changes: &[LicenseChange]) {
    let msg = format!(
        "slicense guardian: {} license change(s) detected",
        changes.len()
    );
    // 尝试多种通知方式
    let _ = std::process::Command::new("notify-send")
        .args(["slicense Guardian", &msg])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}
