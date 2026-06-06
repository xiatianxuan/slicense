use crate::models::{Dependency, LicenseType, ProjectInfo};
use serde::{Deserialize, Serialize};

/// 风险等级
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RiskLevel {
    /// 低风险：宽松许可证
    Low,
    /// 中风险：弱 copyleft 或未知许可证
    Medium,
    /// 高风险：强 copyleft
    High,
    /// 严重：AGPL 或与项目许可证冲突
    Critical,
}

impl std::fmt::Display for RiskLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RiskLevel::Low => write!(f, "LOW"),
            RiskLevel::Medium => write!(f, "MEDIUM"),
            RiskLevel::High => write!(f, "HIGH"),
            RiskLevel::Critical => write!(f, "CRITICAL"),
        }
    }
}

/// 单个依赖的风险评估
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyRisk {
    pub name: String,
    pub version: String,
    pub license: Option<LicenseType>,
    pub risk_level: RiskLevel,
    pub score: u32,
    pub reasons: Vec<String>,
}

/// 项目整体风险报告
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskReport {
    pub project_name: String,
    pub overall_score: u32,
    pub overall_level: RiskLevel,
    pub dependency_risks: Vec<DependencyRisk>,
    pub summary: RiskSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskSummary {
    pub low_count: usize,
    pub medium_count: usize,
    pub high_count: usize,
    pub critical_count: usize,
    pub unknown_license_count: usize,
}

pub struct RiskScorer;

impl RiskScorer {
    /// 评估整个项目的风险
    pub fn assess(project: &ProjectInfo) -> RiskReport {
        let mut dep_risks: Vec<DependencyRisk> = project
            .dependencies
            .iter()
            .map(|dep| Self::assess_dependency(dep, project.license.as_ref()))
            .collect();

        // 按分数降序排列
        dep_risks.sort_by(|a, b| b.score.cmp(&a.score));

        let overall_score = Self::calculate_overall_score(&dep_risks);
        let overall_level = Self::score_to_level(overall_score);

        let summary = RiskSummary {
            low_count: dep_risks.iter().filter(|r| r.risk_level == RiskLevel::Low).count(),
            medium_count: dep_risks.iter().filter(|r| r.risk_level == RiskLevel::Medium).count(),
            high_count: dep_risks.iter().filter(|r| r.risk_level == RiskLevel::High).count(),
            critical_count: dep_risks.iter().filter(|r| r.risk_level == RiskLevel::Critical).count(),
            unknown_license_count: dep_risks.iter().filter(|r| r.license.is_none()).count(),
        };

        RiskReport {
            project_name: project.name.clone(),
            overall_score,
            overall_level,
            dependency_risks: dep_risks,
            summary,
        }
    }

    fn assess_dependency(dep: &Dependency, project_license: Option<&LicenseType>) -> DependencyRisk {
        let mut score: u32 = 0;
        let mut reasons = Vec::new();

        match &dep.license {
            None => {
                score += 60;
                reasons.push("Unknown license".to_string());
            }
            Some(license) => {
                // 基础风险分
                let base_score = match license {
                    LicenseType::Mit | LicenseType::Apache2 | LicenseType::Bsd2
                    | LicenseType::Bsd3 | LicenseType::Isc | LicenseType::Zlib
                    | LicenseType::Unlicense | LicenseType::Cc0
                    | LicenseType::ZeroBsd | LicenseType::Bsl1
                    | LicenseType::CcBy4 => {
                        0
                    }
                    LicenseType::Mpl2 | LicenseType::Lgpl2 | LicenseType::Lgpl3
                    | LicenseType::Epl2 | LicenseType::Osl3 => {
                        20
                    }
                    LicenseType::Gpl2 | LicenseType::Gpl3 => {
                        50
                    }
                    LicenseType::Agpl3 => {
                        70
                    }
                    LicenseType::Custom(_) => {
                        40
                    }
                };
                score += base_score;

                if license.is_copyleft() {
                    reasons.push(format!("Copyleft license: {}", license));
                }
                if matches!(license, LicenseType::Agpl3) {
                    reasons.push("AGPL-3.0: network copyleft obligations".to_string());
                }
                if matches!(license, LicenseType::Custom(_)) {
                    reasons.push("Non-standard license requires manual review".to_string());
                }

                // 检查与项目许可证的兼容性
                if let Some(proj_lic) = project_license {
                    if !crate::core::CompatibilityChecker::is_compatible_static(proj_lic, license) {
                        score += 30;
                        reasons.push(format!(
                            "Incompatible with project license {}",
                            proj_lic
                        ));
                    }
                }
            }
        }

        let risk_level = Self::score_to_level(score);

        DependencyRisk {
            name: dep.name.clone(),
            version: dep.version.clone(),
            license: dep.license.clone(),
            risk_level,
            score,
            reasons,
        }
    }

    fn calculate_overall_score(dep_risks: &[DependencyRisk]) -> u32 {
        if dep_risks.is_empty() {
            return 0;
        }
        // 取最高分和平均分的加权
        let max = dep_risks.iter().map(|r| r.score).max().unwrap_or(0);
        let avg: u32 = dep_risks.iter().map(|r| r.score).sum::<u32>() / dep_risks.len() as u32;
        (max * 6 + avg * 4) / 10
    }

    fn score_to_level(score: u32) -> RiskLevel {
        match score {
            0..=15 => RiskLevel::Low,
            16..=40 => RiskLevel::Medium,
            41..=70 => RiskLevel::High,
            _ => RiskLevel::Critical,
        }
    }

    pub fn print_report(report: &RiskReport) {
        use colored::Colorize;

        println!(
            "\n{}",
            format!("=== Risk Assessment: {} ===", report.project_name)
                .bold()
                .cyan()
        );

        let level_str = match report.overall_level {
            RiskLevel::Low => report.overall_level.to_string().green().bold(),
            RiskLevel::Medium => report.overall_level.to_string().yellow().bold(),
            RiskLevel::High => report.overall_level.to_string().red().bold(),
            RiskLevel::Critical => report.overall_level.to_string().red().bold(),
        };
        println!(
            "{}: {} (score: {})",
            "Overall Risk".bold(),
            level_str,
            report.overall_score
        );

        println!("\n{}", "Summary:".bold());
        println!("  Low:      {}", report.summary.low_count.to_string().green());
        println!("  Medium:   {}", report.summary.medium_count.to_string().yellow());
        println!("  High:     {}", report.summary.high_count.to_string().red());
        println!("  Critical: {}", report.summary.critical_count.to_string().red());
        if report.summary.unknown_license_count > 0 {
            println!(
                "  Unknown:  {}",
                report.summary.unknown_license_count.to_string().yellow()
            );
        }

        // 只显示中等及以上风险的依赖
        let notable: Vec<_> = report
            .dependency_risks
            .iter()
            .filter(|r| r.risk_level >= RiskLevel::Medium)
            .collect();

        if !notable.is_empty() {
            println!("\n{}", "Notable Dependencies:".bold());
            for risk in notable {
                let level_color = match risk.risk_level {
                    RiskLevel::Low => risk.risk_level.to_string().green(),
                    RiskLevel::Medium => risk.risk_level.to_string().yellow(),
                    RiskLevel::High => risk.risk_level.to_string().red(),
                    RiskLevel::Critical => risk.risk_level.to_string().red(),
                };
                let lic = risk
                    .license
                    .as_ref()
                    .map(|l| l.to_string())
                    .unwrap_or_else(|| "UNKNOWN".to_string());
                println!(
                    "  {} v{} [{}] {} ({})",
                    risk.name, risk.version, lic, level_color, risk.score
                );
                for reason in &risk.reasons {
                    println!("    → {}", reason.dimmed());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_dep(name: &str, license: Option<LicenseType>) -> Dependency {
        Dependency {
            name: name.to_string(),
            version: "1.0.0".to_string(),
            license,
            spdx_expression: None,
            repository: None,
            description: None,
            is_direct: true,
        }
    }

    #[test]
    fn test_mit_is_low_risk() {
        let dep = make_dep("serde", Some(LicenseType::Mit));
        let risk = RiskScorer::assess_dependency(&dep, Some(&LicenseType::Mit));
        assert_eq!(risk.risk_level, RiskLevel::Low);
        assert!(risk.reasons.is_empty());
    }

    #[test]
    fn test_agpl_is_high_risk() {
        let dep = make_dep("agpl-lib", Some(LicenseType::Agpl3));
        let risk = RiskScorer::assess_dependency(&dep, Some(&LicenseType::Mit));
        assert!(risk.risk_level >= RiskLevel::High);
        assert!(risk.reasons.iter().any(|r| r.contains("AGPL")));
    }

    #[test]
    fn test_unknown_license_is_medium_risk() {
        let dep = make_dep("unknown-lib", None);
        let risk = RiskScorer::assess_dependency(&dep, Some(&LicenseType::Mit));
        // Unknown license: score=60 → High (41-70 range)
        assert!(risk.risk_level >= RiskLevel::Medium);
        assert!(risk.reasons.iter().any(|r| r.contains("Unknown")));
    }

    #[test]
    fn test_incompatible_license_adds_score() {
        let dep = make_dep("gpl-lib", Some(LicenseType::Gpl3));
        let risk = RiskScorer::assess_dependency(&dep, Some(&LicenseType::Mit));
        assert!(risk.score > 50);
        assert!(risk.reasons.iter().any(|r| r.contains("Incompatible")));
    }

    #[test]
    fn test_project_overall_score() {
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                make_dep("serde", Some(LicenseType::Mit)),
                make_dep("tokio", Some(LicenseType::Mit)),
            ],
        };
        let report = RiskScorer::assess(&project);
        assert_eq!(report.overall_level, RiskLevel::Low);
    }

    #[test]
    fn test_critical_risk_with_agpl() {
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                make_dep("agpl-lib", Some(LicenseType::Agpl3)),
            ],
        };
        let report = RiskScorer::assess(&project);
        // AGPL-3.0 dep in MIT project: base 70 + 30 incompatibility = 100 → Critical
        assert!(report.overall_level >= RiskLevel::High);
        assert_eq!(report.summary.critical_count, 1);
    }
}
