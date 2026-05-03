use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct I18nMessages {
    pub messages: HashMap<String, String>,
}

pub struct I18n {
    current_lang: String,
    messages: HashMap<String, I18nMessages>,
}

/// 全局 i18n 实例
static GLOBAL_I18N: OnceLock<I18n> = OnceLock::new();

/// 初始化全局 i18n
pub fn init(lang: &str) {
    let i18n = I18n::new(lang);
    let _ = GLOBAL_I18N.set(i18n);
}

/// 获取翻译文本
pub fn t(key: &str) -> String {
    if let Some(i18n) = GLOBAL_I18N.get() {
        i18n.t(key)
    } else {
        // 未初始化时回退到英文
        I18n::new("en").t(key)
    }
}

impl I18n {
    pub fn new(lang: &str) -> Self {
        let mut i18n = Self {
            current_lang: lang.to_string(),
            messages: HashMap::new(),
        };
        i18n.load_builtin_languages();
        i18n
    }

    fn load_builtin_languages(&mut self) {
        self.messages.insert("en".to_string(), I18nMessages {
            messages: Self::english_messages(),
        });
        self.messages.insert("zh".to_string(), I18nMessages {
            messages: Self::chinese_messages(),
        });
    }

    pub fn load_custom_language(&mut self, lang: &str, path: &Path) -> anyhow::Result<()> {
        let content = fs::read_to_string(path)?;
        let messages: I18nMessages = toml::from_str(&content)?;
        self.messages.insert(lang.to_string(), messages);
        Ok(())
    }

    pub fn t(&self, key: &str) -> String {
        self.messages
            .get(&self.current_lang)
            .and_then(|msgs| msgs.messages.get(key))
            .cloned()
            .or_else(|| {
                // 回退到英文
                self.messages
                    .get("en")
                    .and_then(|msgs| msgs.messages.get(key))
                    .cloned()
            })
            .unwrap_or_else(|| key.to_string())
    }

    pub fn set_language(&mut self, lang: &str) {
        self.current_lang = lang.to_string();
    }

    pub fn get_language(&self) -> &str {
        &self.current_lang
    }

    pub fn available_languages(&self) -> Vec<&str> {
        self.messages.keys().map(|s| s.as_str()).collect()
    }

    fn english_messages() -> HashMap<String, String> {
        let mut m = HashMap::new();

        // 通用
        m.insert("common.scanning".into(), "Scanning project at".into());
        m.insert("common.project".into(), "Project".into());
        m.insert("common.version".into(), "Version".into());
        m.insert("common.license".into(), "License".into());
        m.insert("common.dependencies".into(), "Dependencies".into());
        m.insert("common.direct".into(), "Direct".into());
        m.insert("common.transitive".into(), "Transitive".into());
        m.insert("common.total".into(), "Total".into());
        m.insert("common.output".into(), "Output".into());
        m.insert("common.success".into(), "Success".into());
        m.insert("common.error".into(), "Error".into());
        m.insert("common.warning".into(), "Warning".into());

        // detect
        m.insert("detect.results".into(), "License Detection Results".into());
        m.insert("detect.dep_details".into(), "Dependency Details".into());

        // generate
        m.insert("generate.success".into(), "License file generated successfully!".into());
        m.insert("generate.readme_section".into(), "Suggested README section".into());

        // check
        m.insert("check.checking".into(), "Checking license compatibility at".into());
        m.insert("check.compatible".into(), "COMPATIBLE".into());
        m.insert("check.incompatible".into(), "INCOMPATIBLE".into());
        m.insert("check.status".into(), "Status".into());
        m.insert("check.errors".into(), "Errors".into());
        m.insert("check.warnings".into(), "Warnings".into());
        m.insert("check.suggestions".into(), "Suggestions".into());

        // report
        m.insert("report.generating".into(), "Generating license report for".into());
        m.insert("report.generated".into(), "Report generated!".into());
        m.insert("report.summary".into(), "Summary".into());
        m.insert("report.total_deps".into(), "Total dependencies".into());
        m.insert("report.direct_deps".into(), "Direct dependencies".into());
        m.insert("report.transitive_deps".into(), "Transitive dependencies".into());
        m.insert("report.license_dist".into(), "License Distribution".into());
        m.insert("report.copyleft_detected".into(), "Copyleft licenses detected".into());
        m.insert("report.unknown_licenses".into(), "Unknown licenses".into());

        // fix
        m.insert("fix.scanning".into(), "Auto-fixing license issues at".into());
        m.insert("fix.no_fixes".into(), "No fixes needed".into());
        m.insert("fix.results".into(), "Fix Results".into());
        m.insert("fix.created_license".into(), "Created LICENSE file with".into());
        m.insert("fix.suggest_add_license".into(), "Consider adding license field to Cargo.toml".into());

        // tree
        m.insert("tree.title".into(), "Dependency Tree".into());

        // scan
        m.insert("scan.scanning".into(), "Scanning projects at".into());
        m.insert("scan.max_depth".into(), "Max depth".into());
        m.insert("scan.found".into(), "Found".into());
        m.insert("scan.projects".into(), "projects".into());

        // sbom
        m.insert("sbom.generating".into(), "Generating SBOM for".into());
        m.insert("sbom.generated".into(), "SBOM generated!".into());

        // audit
        m.insert("audit.report".into(), "License Audit Report".into());
        m.insert("audit.old_snapshot".into(), "Old snapshot".into());
        m.insert("audit.new_scan".into(), "New scan".into());
        m.insert("audit.no_changes".into(), "No license changes detected".into());
        m.insert("audit.added".into(), "Added Dependencies".into());
        m.insert("audit.removed".into(), "Removed Dependencies".into());
        m.insert("audit.changed".into(), "License Changes".into());
        m.insert("audit.unchanged".into(), "Unchanged".into());
        m.insert("audit.snapshot_saved".into(), "Snapshot saved to".into());

        // web
        m.insert("web.starting".into(), "Starting Web UI for".into());
        m.insert("web.running".into(), "Web UI running at".into());
        m.insert("web.press_ctrl_c".into(), "Press Ctrl+C to stop".into());

        // ci
        m.insert("ci.passed".into(), "CI Check Passed".into());
        m.insert("ci.failed".into(), "CI Check Failed".into());

        // config
        m.insert("config.created".into(), "Configuration file created!".into());
        m.insert("config.current".into(), "Current Configuration".into());
        m.insert("config.updated".into(), "Configuration updated!".into());
        m.insert("config.unknown_key".into(), "Unknown configuration key".into());

        // tui
        m.insert("tui.tab_deps".into(), "Dependencies".into());
        m.insert("tui.tab_dist".into(), "Distribution".into());
        m.insert("tui.tab_compat".into(), "Compatibility".into());
        m.insert("tui.search".into(), "Search".into());
        m.insert("tui.quit".into(), "quit".into());
        m.insert("tui.navigate".into(), "navigate".into());
        m.insert("tui.switch".into(), "switch".into());

        // watch
        m.insert("watch.watching".into(), "Watching for changes".into());
        m.insert("watch.press_ctrl_c".into(), "Press Ctrl+C to stop".into());
        m.insert("watch.change_detected".into(), "Change detected".into());
        m.insert("watch.all_compatible".into(), "All licenses compatible".into());

        // hooks
        m.insert("hooks.installed".into(), "slicense pre-commit hook installed!".into());
        m.insert("hooks.already_installed".into(), "slicense hook already installed.".into());
        m.insert("hooks.uninstalled".into(), "slicense pre-commit hook removed!".into());
        m.insert("hooks.not_found".into(), "No pre-commit hook found.".into());
        m.insert("hooks.running".into(), "Running license check (simulating pre-commit hook)...".into());
        m.insert("hooks.check_passed".into(), "License check passed!".into());
        m.insert("hooks.check_failed".into(), "License check failed. Commit aborted.".into());
        m.insert("hooks.location".into(), "Location".into());
        m.insert("hooks.skip_hint".into(), "To skip: git commit --no-verify".into());
        m.insert("hooks.not_git_repo".into(), "Not a git repository".into());

        // 不支持的格式
        m.insert("error.unsupported_format".into(), "Unsupported format".into());
        m.insert("error.unsupported_sbom_format".into(), "Unsupported SBOM format".into());
        m.insert("error.unknown_project_type".into(), "Unable to detect project type".into());

        m
    }

    fn chinese_messages() -> HashMap<String, String> {
        let mut m = HashMap::new();

        // 通用
        m.insert("common.scanning".into(), "正在扫描项目".into());
        m.insert("common.project".into(), "项目".into());
        m.insert("common.version".into(), "版本".into());
        m.insert("common.license".into(), "许可证".into());
        m.insert("common.dependencies".into(), "依赖".into());
        m.insert("common.direct".into(), "直接依赖".into());
        m.insert("common.transitive".into(), "间接依赖".into());
        m.insert("common.total".into(), "总计".into());
        m.insert("common.output".into(), "输出".into());
        m.insert("common.success".into(), "成功".into());
        m.insert("common.error".into(), "错误".into());
        m.insert("common.warning".into(), "警告".into());

        // detect
        m.insert("detect.results".into(), "许可证检测结果".into());
        m.insert("detect.dep_details".into(), "依赖详情".into());

        // generate
        m.insert("generate.success".into(), "许可证文件生成成功！".into());
        m.insert("generate.readme_section".into(), "建议的 README 部分".into());

        // check
        m.insert("check.checking".into(), "正在检查许可证兼容性".into());
        m.insert("check.compatible".into(), "兼容".into());
        m.insert("check.incompatible".into(), "不兼容".into());
        m.insert("check.status".into(), "状态".into());
        m.insert("check.errors".into(), "错误".into());
        m.insert("check.warnings".into(), "警告".into());
        m.insert("check.suggestions".into(), "建议".into());

        // report
        m.insert("report.generating".into(), "正在生成许可证报告".into());
        m.insert("report.generated".into(), "报告已生成！".into());
        m.insert("report.summary".into(), "摘要".into());
        m.insert("report.total_deps".into(), "总依赖数".into());
        m.insert("report.direct_deps".into(), "直接依赖".into());
        m.insert("report.transitive_deps".into(), "间接依赖".into());
        m.insert("report.license_dist".into(), "许可证分布".into());
        m.insert("report.copyleft_detected".into(), "检测到 copyleft 许可证".into());
        m.insert("report.unknown_licenses".into(), "未知许可证".into());

        // fix
        m.insert("fix.scanning".into(), "正在自动修复许可证问题".into());
        m.insert("fix.no_fixes".into(), "无需修复".into());
        m.insert("fix.results".into(), "修复结果".into());
        m.insert("fix.created_license".into(), "已创建 LICENSE 文件，使用".into());
        m.insert("fix.suggest_add_license".into(), "建议在 Cargo.toml 中添加 license 字段".into());

        // tree
        m.insert("tree.title".into(), "依赖树".into());

        // scan
        m.insert("scan.scanning".into(), "正在扫描项目".into());
        m.insert("scan.max_depth".into(), "最大深度".into());
        m.insert("scan.found".into(), "发现".into());
        m.insert("scan.projects".into(), "个项目".into());

        // sbom
        m.insert("sbom.generating".into(), "正在生成 SBOM".into());
        m.insert("sbom.generated".into(), "SBOM 已生成！".into());

        // audit
        m.insert("audit.report".into(), "许可证审计报告".into());
        m.insert("audit.old_snapshot".into(), "旧快照".into());
        m.insert("audit.new_scan".into(), "新扫描".into());
        m.insert("audit.no_changes".into(), "未检测到许可证变更".into());
        m.insert("audit.added".into(), "新增依赖".into());
        m.insert("audit.removed".into(), "移除的依赖".into());
        m.insert("audit.changed".into(), "许可证变更".into());
        m.insert("audit.unchanged".into(), "未变更".into());
        m.insert("audit.snapshot_saved".into(), "快照已保存到".into());

        // web
        m.insert("web.starting".into(), "正在启动 Web UI".into());
        m.insert("web.running".into(), "Web UI 运行于".into());
        m.insert("web.press_ctrl_c".into(), "按 Ctrl+C 停止".into());

        // ci
        m.insert("ci.passed".into(), "CI 检查通过".into());
        m.insert("ci.failed".into(), "CI 检查失败".into());

        // config
        m.insert("config.created".into(), "配置文件已创建！".into());
        m.insert("config.current".into(), "当前配置".into());
        m.insert("config.updated".into(), "配置已更新！".into());
        m.insert("config.unknown_key".into(), "未知的配置项".into());

        // tui
        m.insert("tui.tab_deps".into(), "依赖列表".into());
        m.insert("tui.tab_dist".into(), "分布图".into());
        m.insert("tui.tab_compat".into(), "兼容性".into());
        m.insert("tui.search".into(), "搜索".into());
        m.insert("tui.quit".into(), "退出".into());
        m.insert("tui.navigate".into(), "导航".into());
        m.insert("tui.switch".into(), "切换".into());

        // watch
        m.insert("watch.watching".into(), "正在监听文件变更".into());
        m.insert("watch.press_ctrl_c".into(), "按 Ctrl+C 停止".into());
        m.insert("watch.change_detected".into(), "检测到变更".into());
        m.insert("watch.all_compatible".into(), "所有许可证兼容".into());

        // hooks
        m.insert("hooks.installed".into(), "slicense pre-commit hook 已安装！".into());
        m.insert("hooks.already_installed".into(), "slicense hook 已经安装过了。".into());
        m.insert("hooks.uninstalled".into(), "slicense pre-commit hook 已移除！".into());
        m.insert("hooks.not_found".into(), "未找到 pre-commit hook。".into());
        m.insert("hooks.running".into(), "正在运行许可证检查（模拟 pre-commit hook）...".into());
        m.insert("hooks.check_passed".into(), "许可证检查通过！".into());
        m.insert("hooks.check_failed".into(), "许可证检查失败，提交已中止。".into());
        m.insert("hooks.location".into(), "位置".into());
        m.insert("hooks.skip_hint".into(), "跳过检查: git commit --no-verify".into());
        m.insert("hooks.not_git_repo".into(), "不是 git 仓库".into());

        // 错误
        m.insert("error.unsupported_format".into(), "不支持的格式".into());
        m.insert("error.unsupported_sbom_format".into(), "不支持的 SBOM 格式".into());
        m.insert("error.unknown_project_type".into(), "无法检测项目类型".into());

        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_english_messages() {
        let i18n = I18n::new("en");
        assert_eq!(i18n.t("common.scanning"), "Scanning project at");
        assert_eq!(i18n.t("check.compatible"), "COMPATIBLE");
    }

    #[test]
    fn test_chinese_messages() {
        let i18n = I18n::new("zh");
        assert_eq!(i18n.t("common.scanning"), "正在扫描项目");
        assert_eq!(i18n.t("check.compatible"), "兼容");
    }

    #[test]
    fn test_fallback_to_english() {
        let i18n = I18n::new("fr"); // 法语未定义，应回退到英文
        assert_eq!(i18n.t("common.scanning"), "Scanning project at");
    }

    #[test]
    fn test_missing_key_returns_key() {
        let i18n = I18n::new("en");
        assert_eq!(i18n.t("nonexistent.key"), "nonexistent.key");
    }

    #[test]
    fn test_set_language() {
        let mut i18n = I18n::new("en");
        assert_eq!(i18n.t("common.scanning"), "Scanning project at");
        i18n.set_language("zh");
        assert_eq!(i18n.t("common.scanning"), "正在扫描项目");
    }

    #[test]
    fn test_available_languages() {
        let i18n = I18n::new("en");
        let langs = i18n.available_languages();
        assert!(langs.contains(&"en"));
        assert!(langs.contains(&"zh"));
    }

    #[test]
    fn test_global_i18n() {
        init("zh");
        assert_eq!(t("check.compatible"), "兼容");
    }
}
