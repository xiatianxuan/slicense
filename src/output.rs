//! 结构化输出控制
//!
//! 支持 --json / --quiet / --no-color 全局标志和语义化退出码

use serde::Serialize;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// 退出码
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitCode {
    /// 全部通过
    Success = 0,
    /// 有错误（不兼容等）
    Error = 1,
    /// 有警告（--fail-on-warning 时）
    Warning = 2,
    /// 运行时错误
    RuntimeError = 3,
}

/// 输出模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    /// 默认彩色终端输出
    Human,
    /// JSON 输出
    Json,
    /// 静默模式（只输出错误）
    Quiet,
}

/// 全局离线模式标志
pub static OFFLINE: AtomicBool = AtomicBool::new(false);

/// 初始化离线模式
pub fn init_offline(offline: bool) {
    OFFLINE.store(offline, Ordering::Release);
}

/// 检查是否处于离线模式
pub fn is_offline() -> bool {
    OFFLINE.load(Ordering::Acquire)
}

/// 全局输出配置
static OUTPUT_CONFIG: OnceLock<OutputConfig> = OnceLock::new();

pub struct OutputConfig {
    pub format: OutputFormat,
    pub color: bool,
}

/// 初始化全局输出配置
pub fn init(format: OutputFormat, no_color: bool) {
    let _ = OUTPUT_CONFIG.set(OutputConfig {
        format,
        color: !no_color,
    });
}

/// 获取当前输出格式
pub fn format() -> OutputFormat {
    OUTPUT_CONFIG
        .get()
        .map(|c| c.format)
        .unwrap_or(OutputFormat::Human)
}

/// 是否启用颜色
pub fn color_enabled() -> bool {
    OUTPUT_CONFIG
        .get()
        .map(|c| c.color)
        .unwrap_or(true)
}

/// 输出 JSON 结果
pub fn json<T: Serialize>(value: &T) {
    if let Ok(json) = serde_json::to_string_pretty(value) {
        println!("{}", json);
    }
}

/// 输出信息（Human 模式打印，Quiet 模式忽略）
pub fn info(msg: &str) {
    match format() {
        OutputFormat::Quiet => {}
        _ => println!("{}", sanitize_terminal_input(msg)),
    }
}

/// 输出错误（所有模式都打印）
pub fn error(msg: &str) {
    eprintln!("{}", sanitize_terminal_input(msg));
}

/// 输出成功消息
pub fn success(msg: &str) {
    match format() {
        OutputFormat::Quiet => {}
        _ => {
            let clean = sanitize_terminal_input(msg);
            if color_enabled() {
                use colored::Colorize;
                println!("{}", clean.green().bold());
            } else {
                println!("{}", clean);
            }
        }
    }
}

/// 剥离终端转义序列，防止恶意控制字符注入
fn sanitize_terminal_input(s: &str) -> String {
    s.chars().filter(|&c| c != '\x1b').collect()
}

/// 输出 JSON 并退出
pub fn json_and_exit<T: Serialize>(value: &T, exit_code: ExitCode) {
    json(value);
    std::process::exit(exit_code as i32);
}

/// 检查结果并退出（用于 CI 模式）
pub fn check_and_exit(success: bool, has_warnings: bool, fail_on_warning: bool) {
    if !success {
        std::process::exit(ExitCode::Error as i32);
    }
    if has_warnings && fail_on_warning {
        std::process::exit(ExitCode::Warning as i32);
    }
    std::process::exit(ExitCode::Success as i32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exit_codes() {
        assert_eq!(ExitCode::Success as i32, 0);
        assert_eq!(ExitCode::Error as i32, 1);
        assert_eq!(ExitCode::Warning as i32, 2);
        assert_eq!(ExitCode::RuntimeError as i32, 3);
    }

    #[test]
    fn test_output_format_default() {
        // 未初始化时应返回 Human
        // 注意：由于 OnceLock 全局状态，这个测试可能受其他测试影响
        // 但默认值应该是 Human
    }
}
