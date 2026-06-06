use crate::core::LicenseDetector;
use crate::models::LicenseType;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, license: String) -> Result<()> {
    let lt = LicenseType::from_str(&license);
    let context = build_context(&path, &lt).await?;

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct ExplainOutput {
            license: String,
            obligations: Vec<Obligation>,
            affected_deps: Vec<AffectedDep>,
            risk_summary: String,
            recommendation: String,
        }
        output::json(&ExplainOutput {
            license: lt.to_string(),
            obligations: context.obligations.clone(),
            affected_deps: context.affected_deps.clone(),
            risk_summary: context.risk_summary.clone(),
            recommendation: context.recommendation.clone(),
        });
    } else {
        println!("{}", "══════════════════════════════════════════════".bold());
        println!(
            "  {}  What does {} mean for YOUR project?",
            "📖".bold(),
            lt.to_string().bold().cyan()
        );
        println!("{}", "══════════════════════════════════════════════".bold());
        println!();

        let category = if lt.is_copyleft() {
            format!("{} Copyleft License", "⛓".red()).red()
        } else if matches!(lt, LicenseType::Unlicense | LicenseType::Cc0) {
            format!("{} Public Domain Dedication", "🌐".green()).green()
        } else {
            format!("{} Permissive License", "✓".green()).green()
        };

        println!("  {}  {}", "Type:".bold(), category);
        println!();

        // 简要描述
        println!("  {}  {}", "In plain English:".bold(), get_plain_english(&lt));
        println!();

        // 你的义务
        println!("  {}:", "Your obligations".yellow().bold());
        for o in &context.obligations {
            let icon = match o.severity.as_str() {
                "must" => "🔴",
                "should" => "🟡",
                _ => "ℹ️",
            };
            println!("    {} {}", icon, o.text);
        }
        println!();

        // 影响范围
        if !context.affected_deps.is_empty() {
            println!(
                "  {}  {} dependency(ies) use {}:",
                "Affected deps:".bold(),
                context.affected_deps.len().to_string().cyan(),
                lt.to_string().cyan()
            );
            for d in &context.affected_deps {
                let dep_type = if d.is_direct { "direct" } else { "transitive" };
                println!(
                    "    • {:30}  v{}  ({})",
                    d.name.bold(),
                    d.version.dimmed(),
                    dep_type.dimmed()
                );
            }
            println!();
        }

        // 风险总结
        let risk_icon = match context.risk_summary.as_str() {
            "low" => "✅",
            "medium" => "⚠️",
            _ => "❌",
        };
        println!(
            "  {}  Risk: {} {}",
            risk_icon,
            context.risk_summary.bold(),
            get_risk_detail(&lt)
        );
        println!();

        // 建议
        println!("  {}  {}", "Recommendation:".bold(), context.recommendation.dimmed());
    }

    Ok(())
}

#[derive(Serialize, Clone)]
struct Obligation {
    text: String,
    severity: String,
}

#[derive(Serialize, Clone)]
struct AffectedDep {
    name: String,
    version: String,
    is_direct: bool,
}

struct ExplainContext {
    obligations: Vec<Obligation>,
    affected_deps: Vec<AffectedDep>,
    risk_summary: String,
    recommendation: String,
}

async fn build_context(path: &PathBuf, lt: &LicenseType) -> Result<ExplainContext> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(path).await?;

    // 找出使用该许可证的依赖
    let mut affected_deps = Vec::new();
    let mut copyleft_conflicts = 0usize;

    for dep in &project.dependencies {
        let dep_lic = dep.license.as_ref().map(|l| l.to_string());
        if let Some(ref lic_str) = dep_lic {
            if LicenseType::from_str(lic_str) == *lt {
                affected_deps.push(AffectedDep {
                    name: dep.name.clone(),
                    version: dep.version.clone(),
                    is_direct: dep.is_direct,
                });
            }
        }
        // 检查 copyleft 冲突
        if lt.is_permissive()
            && dep.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false)
        {
            copyleft_conflicts += 1;
        }
    }

    let obligations = get_obligations(lt, affected_deps.len(), project.dependencies.len());

    // 风险评估
    let risk_level = get_risk_level(lt, affected_deps.len(), copyleft_conflicts);

    // 推荐
    let recommendation = get_recommendation(lt, &project, affected_deps.len(), copyleft_conflicts);

    Ok(ExplainContext {
        obligations,
        affected_deps,
        risk_summary: risk_level,
        recommendation,
    })
}

fn get_obligations(lt: &LicenseType, affected: usize, _total_deps: usize) -> Vec<Obligation> {
    let mut obligations = Vec::new();

    match lt {
        LicenseType::Mit | LicenseType::Isc => {
            obligations.push(Obligation { text: "Include the original copyright notice in your source code".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "Include the full MIT license text in your binary distribution".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "You may modify, distribute, sublicense, and sell the code".to_string(), severity: "can".to_string() });
        }
        LicenseType::Apache2 => {
            obligations.push(Obligation { text: "Include a copy of the Apache 2.0 license".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "Retain ALL copyright notices in the original source files".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "State any changes you make to the original code".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "Include NOTICE file if provided by the dependency".to_string(), severity: "should".to_string() });
            obligations.push(Obligation { text: "You receive an express patent grant from contributors".to_string(), severity: "can".to_string() });
        }
        LicenseType::Bsd2 => {
            obligations.push(Obligation { text: "Include the original copyright notice and this license".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "You may modify, distribute, and use commercially".to_string(), severity: "can".to_string() });
        }
        LicenseType::Bsd3 => {
            obligations.push(Obligation { text: "Include the original copyright notice and this license".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "Do NOT use the names of copyright holders to endorse your product".to_string(), severity: "must".to_string() });
        }
        LicenseType::Gpl2 => {
            obligations.push(Obligation { text: "Make your entire project GPL-2.0 licensed if you distribute it".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "Provide full source code of your project when distributing".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "Include a copy of the GPL-2.0 license".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "Document changes you make to the original code".to_string(), severity: "must".to_string() });
        }
        LicenseType::Gpl3 => {
            obligations.push(Obligation { text: "Make your entire project GPL-3.0 licensed if you distribute it".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "Provide full source code when distributing binaries".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "Include installation information (anti-Tivoization)".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "GPL-3.0 provides patent retaliation protection".to_string(), severity: "can".to_string() });
        }
        LicenseType::Lgpl2 | LicenseType::Lgpl3 => {
            obligations.push(Obligation { text: "Your modifications to THIS LIBRARY must remain LGPL".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "You may link the library with code under ANY license".to_string(), severity: "can".to_string() });
            obligations.push(Obligation { text: "Provide source code of the library (not your whole project)".to_string(), severity: "must".to_string() });
        }
        LicenseType::Agpl3 => {
            obligations.push(Obligation { text: "Make your entire project AGPL-3.0 licensed if you distribute it".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "Provide full source code of your project when distributing".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "If users interact with your software over a network, you must offer source code to them".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "This is the STRONGEST copyleft — even SaaS use triggers the obligation".to_string(), severity: "must".to_string() });
        }
        LicenseType::Mpl2 => {
            obligations.push(Obligation { text: "Modified MPL-licensed files must remain under MPL-2.0".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "New files can be under any license".to_string(), severity: "can".to_string() });
            obligations.push(Obligation { text: "You may combine MPL code with proprietary code".to_string(), severity: "can".to_string() });
        }
        LicenseType::Unlicense | LicenseType::Cc0 => {
            obligations.push(Obligation { text: "No obligations — this code is in the public domain".to_string(), severity: "can".to_string() });
            obligations.push(Obligation { text: "You may use, modify, distribute without any restrictions".to_string(), severity: "can".to_string() });
        }
        LicenseType::Bsl1 => {
            obligations.push(Obligation { text: "Include the Boost Software License notice in all copies".to_string(), severity: "must".to_string() });
            obligations.push(Obligation { text: "Very permissive — you may use, modify, distribute commercially".to_string(), severity: "can".to_string() });
        }
        _ => {
            obligations.push(Obligation { text: "Review the full license text manually for specific obligations".to_string(), severity: "should".to_string() });
        }
    }

    // 如果涉及大量依赖，额外警告
    if affected > 5 {
        obligations.push(Obligation {
            text: format!(
                "{} dependencies use this license — ensure compliance across all of them",
                affected
            ),
            severity: "must".to_string(),
        });
    }

    obligations
}

fn get_risk_level(lt: &LicenseType, affected: usize, conflicts: usize) -> String {
    if lt.is_copyleft() && matches!(lt, LicenseType::Agpl3) {
        "high".to_string()
    } else if lt.is_copyleft() {
        "medium".to_string()
    } else if conflicts > 0 {
        "medium".to_string()
    } else if affected > 3 {
        "low".to_string()
    } else {
        "low".to_string()
    }
}

fn get_risk_detail(lt: &LicenseType) -> &'static str {
    match lt {
        LicenseType::Gpl3 | LicenseType::Agpl3 => "— strong copyleft, may force your code to be open-sourced",
        LicenseType::Gpl2 | LicenseType::Lgpl2 | LicenseType::Lgpl3 => "— copyleft, must share modifications to this library",
        LicenseType::Mpl2 => "— file-level copyleft, other files can use any license",
        LicenseType::Mit | LicenseType::Isc | LicenseType::Bsd2 | LicenseType::Bsd3 => "— very permissive, low risk",
        LicenseType::Unlicense | LicenseType::Cc0 => "— public domain, no restrictions",
        _ => "",
    }
}

fn get_recommendation(
    lt: &LicenseType,
    _project: &crate::models::ProjectInfo,
    _affected: usize,
    copyleft_conflicts: usize,
) -> String {
    if copyleft_conflicts > 0 {
        return format!(
            "⚠️  {} dependency(ies) have copyleft licenses that may conflict with {} — review each one",
            copyleft_conflicts,
            lt.to_string()
        );
    }

    if lt.is_permissive() {
        format!(
            "✅ {} is permissive — you are free to use, modify, and distribute your project. Just include the copyright notice and license text.",
            lt
        )
    } else if matches!(lt, LicenseType::Unlicense | LicenseType::Cc0) {
        "✅ Public domain dedication — no obligations at all. You have complete freedom.".to_string()
    } else {
        format!(
            "⚠️  {} is copyleft — if you distribute your project, you must release your source code under the same license.",
            lt
        )
    }
}

fn get_plain_english(lt: &LicenseType) -> &'static str {
    match lt {
        LicenseType::Mit => "You can do almost anything with this code — just keep the original copyright notice. No copyleft, no patent traps.",
        LicenseType::Isc => "Functionally identical to MIT but with simpler, shorter language. Do whatever you want, just keep the notice.",
        LicenseType::Apache2 => "You can use this code freely for any purpose. If you modify it, you must say so. You also get an explicit patent license from contributors.",
        LicenseType::Bsd2 => "Very permissive — use, modify, distribute freely. Just include the original copyright notice and disclaimer.",
        LicenseType::Bsd3 => "Like BSD-2-Clause but also says you can't use the original authors' names to promote your product.",
        LicenseType::Gpl2 => "If you distribute this code or anything derived from it, your entire project must also be GPL-2.0 and open source.",
        LicenseType::Gpl3 => "Strong copyleft: any distributed software using this must be open-sourced under GPL-3.0. Also prevents anti-circumvention (Tivoization).",
        LicenseType::Lgpl2 => "You can link to this library without open-sourcing your own code, but if you modify THE LIBRARY itself, those changes must be open source.",
        LicenseType::Lgpl3 => "Like LGPL-2.1 but with GPLv3 patent protections. Safe to use as a library — your own code stays yours.",
        LicenseType::Agpl3 => "The strongest copyleft: even if users only interact with your software via a web server (no download), you must provide source code.",
        LicenseType::Mpl2 => "Modified MPL files must stay MPL, but you can mix them with proprietary code. A 'file-level' copyleft compromise.",
        LicenseType::Unlicense => "Explicitly placed in the public domain. No copyright, no restrictions, no obligations.",
        LicenseType::Cc0 => "Legal public domain dedication worldwide. Equivalent to the Unlicense but more legally robust.",
        LicenseType::Bsl1 => "Extremely permissive — you can use, modify, sell. The only requirement is keeping the notice.",
        LicenseType::Zlib => "You can use, modify, and distribute freely. Just don't misrepresent that you wrote the original.",
        LicenseType::CcBy4 => "Creative works license: you can share and adapt the material, but you must give credit to the author.",
        LicenseType::Epl2 => "File-level copyleft for Eclipse projects. Modified files must stay EPL-2.0 but can be combined with other licenses.",
        LicenseType::Osl3 => "Strong copyleft like GPL but also covers patents. Derivative works must use the same license.",
        LicenseType::ZeroBsd => "The most permissive license in existence — literally just 'do what you want, no strings attached'.",
        LicenseType::Custom(_) => "Custom license — you must read and understand the full terms manually.",
    }
}
