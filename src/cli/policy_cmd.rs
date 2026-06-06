use crate::core::LicenseDetector;
use crate::output;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::PolicyAction;

/// 策略文件结构
#[derive(Debug, Deserialize, Serialize)]
pub struct LicensePolicy {
    /// 策略名称
    pub name: Option<String>,
    /// 策略描述
    pub description: Option<String>,
    /// 许可证规则
    #[serde(default)]
    pub rules: Vec<PolicyRule>,
    /// 按包覆盖规则
    #[serde(default)]
    pub overrides: Vec<PackageOverride>,
    /// 警告时是否失败
    #[serde(default)]
    pub fail_on_warning: bool,
    /// 错误时是否失败
    #[serde(default)]
    pub fail_on_error: bool,
    /// 忽略的包
    #[serde(default)]
    pub ignore_packages: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PolicyRule {
    /// 许可证标识符
    pub license: String,
    /// 动作: allow, deny, warn
    pub action: String,
    /// 备注
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PackageOverride {
    /// 包名
    pub package: String,
    /// 许可证
    pub license: String,
    /// 动作
    pub action: String,
    /// 原因
    pub reason: Option<String>,
}

pub async fn run(path: PathBuf, action: PolicyAction) -> Result<()> {
    match action {
        PolicyAction::Apply { policy_file } => run_apply(path, policy_file).await,
        PolicyAction::Check { policy_file } => run_check(path, policy_file).await,
    }
}

async fn run_apply(path: PathBuf, policy_file: PathBuf) -> Result<()> {
    let policy = load_policy(&policy_file)?;

    let mut config = crate::config::SlicenseConfig::default();

    // 转换规则
    for rule in &policy.rules {
        match rule.action.as_str() {
            "allow" => {
                if !config.ci.allowed_licenses.contains(&rule.license) {
                    config.ci.allowed_licenses.push(rule.license.clone());
                }
            }
            "deny" => {
                if !config.ci.denied_licenses.contains(&rule.license) {
                    config.ci.denied_licenses.push(rule.license.clone());
                }
            }
            "warn" => {
                // warn 类型：不做 allow/deny，但记录到 custom_rules
                config.custom_rules.push(crate::config::CustomRule {
                    name: format!("policy-warn-{}", rule.license),
                    license: rule.license.clone(),
                    rule_type: "warn".to_string(),
                    description: rule.reason.clone(),
                });
            }
            _ => anyhow::bail!("Unknown action '{}' in policy rule for '{}'", rule.action, rule.license),
        }
    }

    // CI 配置
    config.ci.fail_on_warning = policy.fail_on_warning;
    config.ci.fail_on_error = policy.fail_on_error;

    // 忽略的包
    config.ignore_packages = policy.ignore_packages.clone();

    // 保存
    config.save(&path)?;

    let rule_count = policy.rules.len();
    let override_count = policy.overrides.len();

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct ApplyResult {
            applied_rules: usize,
            applied_overrides: usize,
            config_file: String,
        }
        output::json(&ApplyResult {
            applied_rules: rule_count,
            applied_overrides: override_count,
            config_file: path.join(".slicense.toml").display().to_string(),
        });
    } else {
        println!(
            "{} {}",
            "✓".green().bold(),
            format!("Policy applied from {}", policy_file.display()).bold()
        );
        println!(
            "  {} rules, {} overrides → {}",
            rule_count.to_string().cyan(),
            override_count.to_string().cyan(),
            path.join(".slicense.toml").display().to_string().dimmed()
        );
    }

    Ok(())
}

async fn run_check(path: PathBuf, policy_file: PathBuf) -> Result<()> {
    let policy = load_policy(&policy_file)?;

    // 先检测项目
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let mut violations: Vec<Violation> = Vec::new();
    let mut warnings: Vec<Violation> = Vec::new();

    for dep in &project.dependencies {
        // 检查是否被忽略
        if policy.ignore_packages.contains(&dep.name) {
            continue;
        }

        let dep_license = dep
            .license
            .as_ref()
            .map(|l| l.to_string())
            .unwrap_or_else(|| "UNKNOWN".to_string());

        // 先检查 override
        let mut matched = false;
        for ovr in &policy.overrides {
            if ovr.package == dep.name && ovr.license == dep_license {
                matched = true;
                match ovr.action.as_str() {
                    "deny" => violations.push(Violation {
                        package: dep.name.clone(),
                        version: dep.version.clone(),
                        license: dep_license.clone(),
                        action: "deny".to_string(),
                        reason: ovr.reason.clone(),
                    }),
                    "warn" => warnings.push(Violation {
                        package: dep.name.clone(),
                        version: dep.version.clone(),
                        license: dep_license.clone(),
                        action: "warn".to_string(),
                        reason: ovr.reason.clone(),
                    }),
                    _ => {}
                }
                break;
            }
        }
        if matched {
            continue;
        }

        // 再检查规则
        for rule in &policy.rules {
            if rule.license == dep_license || rule.license == "*" {
                match rule.action.as_str() {
                    "deny" => violations.push(Violation {
                        package: dep.name.clone(),
                        version: dep.version.clone(),
                        license: dep_license.clone(),
                        action: "deny".to_string(),
                        reason: rule.reason.clone(),
                    }),
                    "warn" => warnings.push(Violation {
                        package: dep.name.clone(),
                        version: dep.version.clone(),
                        license: dep_license.clone(),
                        action: "warn".to_string(),
                        reason: rule.reason.clone(),
                    }),
                    _ => {}
                }
                break;
            }
        }
    }

    let has_violations = !violations.is_empty();
    let has_warnings = !warnings.is_empty();
    let fail = has_violations || (has_warnings && policy.fail_on_warning);

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct PolicyCheckResult {
            passed: bool,
            violations: Vec<Violation>,
            warnings: Vec<Violation>,
            total_deps: usize,
        }
        output::json(&PolicyCheckResult {
            passed: !fail,
            violations,
            warnings,
            total_deps: project.dependencies.len(),
        });
    } else {
        if violations.is_empty() && warnings.is_empty() {
            println!(
                "{} {}",
                "✓".green().bold(),
                format!(
                    "Policy '{}' passed — all {} dependencies comply",
                    policy.name.as_deref().unwrap_or("unnamed"),
                    project.dependencies.len()
                )
            );
        } else {
            if !violations.is_empty() {
                println!("{}", "✗ Policy violations:".red().bold());
                for v in &violations {
                    println!(
                        "  {} v{} [{}] — denied: {}",
                        v.package.bold(),
                        v.version.dimmed(),
                        v.license.red(),
                        v.reason.as_deref().unwrap_or("not allowed").dimmed()
                    );
                }
            }
            if !warnings.is_empty() {
                println!("{}", "! Policy warnings:".yellow().bold());
                for w in &warnings {
                    println!(
                        "  {} v{} [{}] — {}",
                        w.package.bold(),
                        w.version.dimmed(),
                        w.license.yellow(),
                        w.reason.as_deref().unwrap_or("flagged").dimmed()
                    );
                }
            }
        }
    }

    if fail {
        std::process::exit(1);
    }

    Ok(())
}

#[derive(Debug, Serialize)]
struct Violation {
    package: String,
    version: String,
    license: String,
    action: String,
    reason: Option<String>,
}

fn load_policy(path: &PathBuf) -> Result<LicensePolicy> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read policy file: {}", path.display()))?;

    let policy: LicensePolicy = if path.extension().map(|e| e == "yaml" || e == "yml").unwrap_or(false) {
        serde_yaml::from_str(&content)
            .with_context(|| format!("Failed to parse YAML policy: {}", path.display()))?
    } else {
        toml::from_str(&content)
            .with_context(|| format!("Failed to parse TOML policy: {}", path.display()))?
    };

    Ok(policy)
}
