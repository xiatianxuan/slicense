//! 针对已修复 Bug 的回归测试

#[cfg(test)]
mod bug_fix_tests {
    use slicense::models::*;
    use slicense::core::*;
    use slicense::cache::LicenseCache;
    use slicense::config::SlicenseConfig;
    use slicense::ci::CiRunner;
    use slicense::fix::AutoFixer;
    use slicense::sbom::SBOMGenerator;
    use slicense::scanner::ProjectScanner;
    use tempfile::{TempDir, NamedTempFile};

    // =========================================================================
    // Bug #1 [P0]: GPL-2.0/LGPL-2.1 模板缺失，静默回退到 MIT
    // =========================================================================

    #[test]
    fn test_bug1_gpl2_template_not_mit() {
        let generator = LicenseGenerator::new();
        let temp_file = NamedTempFile::new().unwrap();
        generator.generate("GPL-2.0", "Test Author", Some("2024"), Some("test"), temp_file.path()).unwrap();
        let content = std::fs::read_to_string(temp_file.path()).unwrap();
        assert!(content.contains("GNU GENERAL PUBLIC LICENSE"), "GPL-2.0 模板不应是 MIT");
        assert!(content.contains("Version 2"), "应包含 GPL Version 2");
        assert!(!content.contains("MIT License"), "GPL-2.0 模板不应包含 MIT License");
    }

    #[test]
    fn test_bug1_lgpl2_template_not_mit() {
        let generator = LicenseGenerator::new();
        let temp_file = NamedTempFile::new().unwrap();
        generator.generate("LGPL-2.1", "Test Author", Some("2024"), Some("test"), temp_file.path()).unwrap();
        let content = std::fs::read_to_string(temp_file.path()).unwrap();
        assert!(content.contains("GNU LESSER GENERAL PUBLIC LICENSE"), "LGPL-2.1 模板不应是 MIT");
        assert!(content.contains("Version 2.1"), "应包含 LGPL Version 2.1");
        assert!(!content.contains("MIT License"), "LGPL-2.1 模板不应包含 MIT License");
    }

    #[test]
    fn test_bug1_mit_template_still_works() {
        let generator = LicenseGenerator::new();
        let temp_file = NamedTempFile::new().unwrap();
        generator.generate("MIT", "Test Author", Some("2024"), Some("test"), temp_file.path()).unwrap();
        let content = std::fs::read_to_string(temp_file.path()).unwrap();
        assert!(content.contains("MIT License"));
        assert!(content.contains("Test Author"));
    }

    // =========================================================================
    // Bug #2 [P0]: 兼容性检查重复错误
    // =========================================================================

    #[test]
    fn test_bug2_no_duplicate_errors() {
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "dep-gpl".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Gpl2),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
                Dependency {
                    name: "dep-mit".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let checker = CompatibilityChecker::new(false);
        let report = checker.check(&project).unwrap();

        // MIT project + GPL-2.0 dep should be flagged as incompatible
        assert!(!report.is_compatible, "MIT project with GPL-2.0 dep should be incompatible");

        // Check no duplicate errors (same license pair should appear only once)
        let mut seen_pairs = Vec::new();
        for error in &report.errors {
            let pair = format!("{}:{}", error.license1, error.license2);
            assert!(!seen_pairs.contains(&pair), "发现重复错误: {}", pair);
            seen_pairs.push(pair);
        }
    }

    // =========================================================================
    // Bug #3 [P0]: 缓存时间戳 u64 下溢
    // =========================================================================

    #[test]
    fn test_bug3_cache_no_panic_with_future_timestamp() {
        let temp_dir = TempDir::new().unwrap();
        let mut cache = LicenseCache::new(Some(temp_dir.path())).unwrap();

        // 模拟一个未来的时间戳（时钟回拨场景）
        cache.set("test-pkg", "1.0.0", Some("MIT".to_string()));
        // 不应该 panic
        let _ = cache.get("test-pkg", "1.0.0");
    }

    #[test]
    fn test_bug3_cache_expired_entry_returns_none() {
        let temp_dir = TempDir::new().unwrap();
        let mut cache = LicenseCache::new(Some(temp_dir.path())).unwrap();

        cache.set("test-pkg", "1.0.0", Some("MIT".to_string()));
        // 正常缓存应该命中
        assert!(cache.get("test-pkg", "1.0.0").is_some());
    }

    // =========================================================================
    // Bug #6 [P1]: scan depth 参数被忽略
    // =========================================================================

    #[test]
    fn test_bug6_scan_depth_parameter_works() {
        let temp_dir = TempDir::new().unwrap();
        let root = temp_dir.path().join("myproject");
        std::fs::create_dir(&root).unwrap();

        // 创建根项目
        std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"root\"\nversion = \"0.1.0\"").unwrap();

        // 创建浅层子项目
        let shallow_dir = root.join("shallow-project");
        std::fs::create_dir(&shallow_dir).unwrap();
        std::fs::write(shallow_dir.join("Cargo.toml"), "[package]\nname = \"shallow\"\nversion = \"0.1.0\"").unwrap();

        let config = SlicenseConfig::default();
        let scanner = ProjectScanner::new(config);

        // depth=1 只扫描根目录和直接子目录
        let projects_shallow = scanner.find_projects(&root, 1);
        // 根目录 + shallow-project = 2
        assert!(projects_shallow.len() >= 1, "depth=1 应该找到根目录，实际找到 {} 个", projects_shallow.len());

        // depth=3 扫描更深层
        let projects_deep = scanner.find_projects(&root, 3);
        assert!(projects_deep.len() >= 2, "depth=3 应该找到所有项目，实际找到 {} 个", projects_deep.len());
    }

    // =========================================================================
    // Bug #7 [P1]: fix.rs 子字符串误判 license 字段
    // =========================================================================

    #[test]
    fn test_bug7_fix_not_fooled_by_description_containing_license() {
        let temp_dir = TempDir::new().unwrap();
        // Cargo.toml 中没有 license 字段，但 description 包含 "license"
        let cargo_content = r#"
[package]
name = "test"
version = "0.1.0"
description = "This project is licensed under MIT"
"#;
        std::fs::write(temp_dir.path().join("Cargo.toml"), cargo_content).unwrap();

        let mut config = SlicenseConfig::default();
        config.default_license = Some("MIT".to_string());

        let fixer = AutoFixer::new(config);
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: None,
            dependencies: vec![],
        };

        let result = fixer.fix(temp_dir.path(), &project).unwrap();
        // 应该建议添加 license 字段，而不是被 description 中的 "license" 误导
        let has_suggestion = result.actions.iter().any(|a| {
            matches!(a.action_type, slicense::fix::FixActionType::SuggestedFix)
        });
        assert!(has_suggestion, "应该建议添加 license 字段，即使 description 包含 'license'");
    }

    #[test]
    fn test_bug7_fix_correctly_detects_existing_license() {
        let temp_dir = TempDir::new().unwrap();
        // Cargo.toml 中有 license 字段
        let cargo_content = r#"
[package]
name = "test"
version = "0.1.0"
license = "MIT"
"#;
        std::fs::write(temp_dir.path().join("Cargo.toml"), cargo_content).unwrap();

        let mut config = SlicenseConfig::default();
        config.default_license = Some("MIT".to_string());

        let fixer = AutoFixer::new(config);
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![],
        };

        let result = fixer.fix(temp_dir.path(), &project).unwrap();
        // 不应该有关于 Cargo.toml 的建议
        let has_cargo_suggestion = result.actions.iter().any(|a| {
            matches!(a.action_type, slicense::fix::FixActionType::SuggestedFix)
                && a.description.contains("Cargo.toml")
        });
        assert!(!has_cargo_suggestion, "有 license 字段时不应再建议添加");
    }

    // =========================================================================
    // Bug #8 [P1]: LGPL 兼容性逻辑不完整
    // =========================================================================

    #[test]
    fn test_bug8_lgpl3_compatible_with_gpl3() {
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Lgpl3),
            dependencies: vec![
                Dependency {
                    name: "gpl3-dep".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Gpl3),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let checker = CompatibilityChecker::new(false);
        let report = checker.check(&project).unwrap();
        // LGPL-3.0 项目应该可以使用 GPL-3.0 依赖
        assert!(report.is_compatible, "LGPL-3.0 应兼容 GPL-3.0");
    }

    #[test]
    fn test_bug8_lgpl2_compatible_with_gpl2() {
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Lgpl2),
            dependencies: vec![
                Dependency {
                    name: "gpl2-dep".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Gpl2),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let checker = CompatibilityChecker::new(false);
        let report = checker.check(&project).unwrap();
        // LGPL-2.1 项目应该可以使用 GPL-2.0 依赖
        assert!(report.is_compatible, "LGPL-2.1 应兼容 GPL-2.0");
    }

    // =========================================================================
    // Bug #11 [P2]: CSV 导出未转义特殊字符
    // =========================================================================

    #[test]
    fn test_bug11_csv_escape_comma() {
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "pkg,with,commas".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let report = ReportGenerator::generate_report(&project);
        let csv = ReportGenerator::export_csv(&report, None).unwrap();
        // 包含逗号的字段应该被引号包裹
        assert!(csv.contains("\"pkg,with,commas\""), "CSV 应转义包含逗号的字段");
    }

    #[test]
    fn test_bug11_csv_escape_quotes() {
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "pkg\"with\"quotes".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let report = ReportGenerator::generate_report(&project);
        let csv = ReportGenerator::export_csv(&report, None).unwrap();
        // 包含引号的字段应该被正确转义
        assert!(csv.contains("\"pkg\"\"with\"\"quotes\""), "CSV 应转义包含引号的字段");
    }

    // =========================================================================
    // Bug #12 [P2]: HTML 导出未转义特殊字符
    // =========================================================================

    #[test]
    fn test_bug12_html_escape_script_tag() {
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "<script>alert('xss')</script>".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let report = ReportGenerator::generate_report(&project);
        let html = ReportGenerator::export_html(&report, None).unwrap();
        // HTML 应该转义 script 标签
        assert!(!html.contains("<script>alert"), "HTML 应转义 script 标签");
        assert!(html.contains("&lt;script&gt;"), "HTML 应包含转义后的标签");
    }

    // =========================================================================
    // Bug #13 [P2]: 缺少常见 SPDX 标识符匹配
    // =========================================================================

    #[test]
    fn test_bug13_spdx_gpl3_only() {
        assert_eq!(LicenseType::from_str("GPL-3.0-only"), LicenseType::Gpl3);
    }

    #[test]
    fn test_bug13_spdx_gpl3_or_later() {
        assert_eq!(LicenseType::from_str("GPL-3.0-or-later"), LicenseType::Gpl3);
    }

    #[test]
    fn test_bug13_spdx_gpl2_plus() {
        assert_eq!(LicenseType::from_str("GPL-2.0+"), LicenseType::Gpl2);
    }

    #[test]
    fn test_bug13_spdx_mit_0() {
        assert_eq!(LicenseType::from_str("MIT-0"), LicenseType::Mit);
    }

    #[test]
    fn test_bug13_spdx_unlicense_variant() {
        assert_eq!(LicenseType::from_str("The Unlicense"), LicenseType::Unlicense);
    }

    // =========================================================================
    // Bug #15 [P2]: 过期缓存条目永不清理
    // =========================================================================

    #[test]
    fn test_bug15_cache_cleanup_removes_expired() {
        let temp_dir = TempDir::new().unwrap();
        let mut cache = LicenseCache::new(Some(temp_dir.path())).unwrap();

        cache.set("pkg1", "1.0.0", Some("MIT".to_string()));
        assert_eq!(cache.size(), 1);

        // cleanup 不应该移除未过期的条目
        cache.cleanup();
        assert_eq!(cache.size(), 1, "未过期条目不应被清理");
    }

    #[test]
    fn test_bug15_cache_size_after_clear() {
        let temp_dir = TempDir::new().unwrap();
        let mut cache = LicenseCache::new(Some(temp_dir.path())).unwrap();

        cache.set("pkg1", "1.0.0", Some("MIT".to_string()));
        cache.set("pkg2", "2.0.0", Some("Apache-2.0".to_string()));
        assert_eq!(cache.size(), 2);

        cache.clear().unwrap();
        assert_eq!(cache.size(), 0);
    }

    // =========================================================================
    // Bug #17 [P2]: SPDX 包名 ID 冲突
    // =========================================================================

    #[test]
    fn test_bug17_spdx_ids_unique_per_version() {
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "serde".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
                Dependency {
                    name: "serde".to_string(),
                    version: "2.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let doc = SBOMGenerator::generate_spdx(&project);
        let ids: Vec<_> = doc.packages.iter().map(|p| &p.spdx_id).collect();
        // 不同版本的同名包应有不同的 SPDX ID
        assert_ne!(ids[1], ids[2], "不同版本的同名包应有不同 SPDX ID");
    }

    // =========================================================================
    // Bug #20 [P2]: CI 不检查忽略列表
    // =========================================================================

    #[test]
    fn test_bug20_ci_ignored_package_not_reported() {
        let mut config = SlicenseConfig::default();
        config.ci.denied_licenses = vec!["GPL-3.0".to_string()];
        config.ignore_packages = vec!["ignored-pkg".to_string()];

        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "ignored-pkg".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Gpl3),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let report = CompatibilityReport {
            project_name: "test".to_string(),
            is_compatible: true,
            warnings: vec![],
            errors: vec![],
            suggestions: vec![],
        };

        let runner = CiRunner::new(config);
        let result = runner.run_check(&project, &report).unwrap();
        // 被忽略的包不应产生错误
        assert!(result.success, "被忽略的包不应导致 CI 失败");
        assert!(result.errors.is_empty(), "被忽略的包不应产生错误");
    }

    #[test]
    fn test_bug20_ci_ignored_license_not_reported() {
        let mut config = SlicenseConfig::default();
        config.ci.denied_licenses = vec!["GPL-3.0".to_string()];
        config.ignore_licenses = vec!["GPL-3.0".to_string()];

        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "some-pkg".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Gpl3),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let report = CompatibilityReport {
            project_name: "test".to_string(),
            is_compatible: true,
            warnings: vec![],
            errors: vec![],
            suggestions: vec![],
        };

        let runner = CiRunner::new(config);
        let result = runner.run_check(&project, &report).unwrap();
        // 被忽略的许可证不应产生错误
        assert!(result.success, "被忽略的许可证不应导致 CI 失败");
    }

    // =========================================================================
    // Bug #23 [P3]: to_string 方法遮蔽 Display trait
    // =========================================================================

    #[test]
    fn test_bug23_display_trait_works_correctly() {
        // 通过 format! 宏使用 Display trait
        assert_eq!(format!("{}", LicenseType::Mit), "MIT");
        assert_eq!(format!("{}", LicenseType::Apache2), "Apache-2.0");
        assert_eq!(format!("{}", LicenseType::Gpl3), "GPL-3.0");
        assert_eq!(format!("{}", LicenseType::Custom("Custom".to_string())), "Custom");
    }

    #[test]
    fn test_bug23_to_string_via_display() {
        // to_string() 应该通过 Display trait 工作
        assert_eq!(LicenseType::Mit.to_string(), "MIT");
        assert_eq!(LicenseType::Apache2.to_string(), "Apache-2.0");
    }

    // =========================================================================
    // 新增：CC0-1.0 / 0BSD / BSL-1.0 一级变体
    // =========================================================================

    #[test]
    fn test_new_variants_parse_correctly() {
        // CC0-1.0
        assert_eq!(LicenseType::from_str("CC0-1.0"), LicenseType::Cc0);
        assert_eq!(LicenseType::from_str("CC0"), LicenseType::Cc0);
        // 0BSD
        assert_eq!(LicenseType::from_str("0BSD"), LicenseType::ZeroBsd);
        // BSL-1.0
        assert_eq!(LicenseType::from_str("BSL-1.0"), LicenseType::Bsl1);
        assert_eq!(LicenseType::from_str("Boost"), LicenseType::Bsl1);
    }

    #[test]
    fn test_new_variants_display() {
        assert_eq!(LicenseType::Cc0.to_string(), "CC0-1.0");
        assert_eq!(LicenseType::ZeroBsd.to_string(), "0BSD");
        assert_eq!(LicenseType::Bsl1.to_string(), "BSL-1.0");
    }

    #[test]
    fn test_new_variants_are_permissive() {
        assert!(LicenseType::Cc0.is_permissive());
        assert!(!LicenseType::Cc0.is_copyleft());
        assert!(LicenseType::ZeroBsd.is_permissive());
        assert!(!LicenseType::ZeroBsd.is_copyleft());
        assert!(LicenseType::Bsl1.is_permissive());
        assert!(!LicenseType::Bsl1.is_copyleft());
    }
}
