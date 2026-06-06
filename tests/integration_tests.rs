use slicense::models::*;
use slicense::core::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_license_type_from_str() {
        assert_eq!(LicenseType::from_str("MIT"), LicenseType::Mit);
        assert_eq!(LicenseType::from_str("Apache-2.0"), LicenseType::Apache2);
        assert_eq!(LicenseType::from_str("GPL-3.0"), LicenseType::Gpl3);
        assert_eq!(LicenseType::from_str("BSD-3-Clause"), LicenseType::Bsd3);
        assert!(matches!(LicenseType::from_str("CustomLicense"), LicenseType::Custom(_)));
    }

    #[test]
    fn test_license_type_parse_via_fromstr_trait() {
        assert_eq!("MIT".parse::<LicenseType>().unwrap(), LicenseType::Mit);
        assert_eq!("Apache-2.0".parse::<LicenseType>().unwrap(), LicenseType::Apache2);
        assert_eq!("GPL-3.0".parse::<LicenseType>().unwrap(), LicenseType::Gpl3);
        // Custom licenses should also parse (never fails)
        assert!(matches!("CustomLicense".parse::<LicenseType>().unwrap(), LicenseType::Custom(_)));
    }

    #[test]
    fn test_license_type_display() {
        assert_eq!(LicenseType::Mit.to_string(), "MIT");
        assert_eq!(LicenseType::Apache2.to_string(), "Apache-2.0");
        assert_eq!(LicenseType::Gpl3.to_string(), "GPL-3.0");
    }

    #[test]
    fn test_license_copyleft() {
        assert!(LicenseType::Gpl2.is_copyleft());
        assert!(LicenseType::Gpl3.is_copyleft());
        assert!(LicenseType::Lgpl3.is_copyleft());
        assert!(!LicenseType::Mit.is_copyleft());
        assert!(!LicenseType::Apache2.is_copyleft());
        assert!(!LicenseType::Bsd3.is_copyleft());
    }

    #[test]
    fn test_license_permissive() {
        assert!(LicenseType::Mit.is_permissive());
        assert!(LicenseType::Apache2.is_permissive());
        assert!(LicenseType::Bsd3.is_permissive());
        assert!(!LicenseType::Gpl3.is_permissive());
        assert!(!LicenseType::Lgpl3.is_permissive());
    }

    #[test]
    fn test_generate_license_file() {
        use std::fs;
        use tempfile::NamedTempFile;

        let generator = LicenseGenerator::new();
        let temp_file = NamedTempFile::new().unwrap();
        let path = temp_file.path();

        generator.generate("MIT", "Test Author", Some("2024"), Some("test-project"), path).unwrap();

        let content = fs::read_to_string(path).unwrap();
        assert!(content.contains("MIT License"));
        assert!(content.contains("Test Author"));
        assert!(content.contains("2024"));
    }

    #[test]
    fn test_readme_section_generation() {
        let section = LicenseGenerator::generate_readme_section("MIT");
        assert!(section.contains("## License"));
        assert!(section.contains("MIT"));
        assert!(section.contains("LICENSE"));
    }

    #[test]
    fn test_compatibility_check_with_permissive() {
        let project = ProjectInfo {
            name: "test-project".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "dep1".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
                Dependency {
                    name: "dep2".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Apache2),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let checker = CompatibilityChecker::new(false);
        let report = checker.check(&project).unwrap();
        assert!(report.is_compatible);
        assert!(report.errors.is_empty());
    }

    #[test]
    fn test_compatibility_check_with_unknown_license() {
        let project = ProjectInfo {
            name: "test-project".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "unknown-dep".to_string(),
                    version: "1.0.0".to_string(),
                    license: None,
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let checker = CompatibilityChecker::new(false);
        let report = checker.check(&project).unwrap();
        assert!(report.is_compatible);
        assert!(!report.warnings.is_empty());
    }

    #[test]
    fn test_compatibility_check_strict_mode() {
        let project = ProjectInfo {
            name: "test-project".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "unknown-dep".to_string(),
                    version: "1.0.0".to_string(),
                    license: None,
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let checker = CompatibilityChecker::new(true);
        let report = checker.check(&project).unwrap();
        assert!(!report.suggestions.is_empty());
    }

    #[test]
    fn test_report_generation() {
        let project = ProjectInfo {
            name: "test-project".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "dep1".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
                Dependency {
                    name: "dep2".to_string(),
                    version: "2.0.0".to_string(),
                    license: Some(LicenseType::Apache2),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: false,
                },
            ],
        };

        let report = ReportGenerator::generate_report(&project);
        assert_eq!(report.project_name, "test-project");
        assert_eq!(report.summary.total_dependencies, 2);
        assert_eq!(report.summary.direct_dependencies, 1);
        assert_eq!(report.summary.transitive_dependencies, 1);
        assert!(!report.summary.has_copyleft);
    }

    #[test]
    fn test_markdown_export() {
        let project = ProjectInfo {
            name: "test-project".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "dep1".to_string(),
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
        let md = ReportGenerator::export_markdown(&report, None).unwrap();

        assert!(md.contains("# License Report: test-project"));
        assert!(md.contains("**Version:** 0.1.0"));
        assert!(md.contains("dep1"));
        assert!(md.contains("MIT"));
    }

    #[test]
    fn test_json_export() {
        let project = ProjectInfo {
            name: "test-project".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "dep1".to_string(),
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
        let json = ReportGenerator::export_json(&report, None).unwrap();

        assert!(json.contains("\"project_name\": \"test-project\""));
        assert!(json.contains("\"dep1\""));
    }
}
