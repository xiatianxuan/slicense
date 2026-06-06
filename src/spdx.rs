use crate::models::LicenseType;
use serde::{Deserialize, Serialize};
use std::fmt;

/// SPDX 许可证表达式 AST
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpdxExpression {
    /// 单一许可证
    Simple(LicenseType),
    /// 许可证 WITH 例外（如 `MIT WITH LLVM-exception`）
    With(Box<SpdxExpression>, String),
    /// AND 组合（如 `MIT AND Apache-2.0`）
    And(Box<SpdxExpression>, Box<SpdxExpression>),
    /// OR 选择（如 `MIT OR Apache-2.0`）
    Or(Box<SpdxExpression>, Box<SpdxExpression>),
}

impl SpdxExpression {
    /// 解析 SPDX 表达式字符串
    pub fn parse(input: &str) -> Result<Self, SpdxParseError> {
        let tokens = tokenize(input)?;
        let mut parser = Parser::new(tokens);
        let expr = parser.parse_or()?;
        if parser.peek().is_some() {
            return Err(SpdxParseError::UnexpectedToken(
                parser.current_token_text(),
            ));
        }
        Ok(expr)
    }

    /// 获取表达式中所有叶子许可证
    pub fn licenses(&self) -> Vec<&LicenseType> {
        match self {
            SpdxExpression::Simple(l) => vec![l],
            SpdxExpression::With(inner, _) => inner.licenses(),
            SpdxExpression::And(l, r) | SpdxExpression::Or(l, r) => {
                let mut result = l.licenses();
                result.extend(r.licenses());
                result
            }
        }
    }

    /// 是否包含 copyleft 许可证
    pub fn has_copyleft(&self) -> bool {
        self.licenses().iter().any(|l| l.is_copyleft())
    }

    /// 是否包含未知/自定义许可证
    pub fn has_unknown(&self) -> bool {
        self.licenses().iter().any(|l| matches!(l, LicenseType::Custom(_)))
    }

    /// 展开为单一许可证（仅当表达式是单许可证或 OR 取第一个时）
    /// 用于需要单一 LicenseType 的场景
    pub fn primary_license(&self) -> LicenseType {
        match self {
            SpdxExpression::Simple(l) => l.clone(),
            SpdxExpression::With(inner, _) => inner.primary_license(),
            SpdxExpression::And(l, _) | SpdxExpression::Or(l, _) => l.primary_license(),
        }
    }

    /// 检查给定项目许可证是否与该表达式兼容
    pub fn is_compatible_with(&self, project_license: &LicenseType) -> bool {
        self.is_compatible_with_inner(project_license, 0)
    }

    fn is_compatible_with_inner(&self, project_license: &LicenseType, depth: usize) -> bool {
        const MAX_DEPTH: usize = 256;
        if depth > MAX_DEPTH {
            return false; // 深度超限，保守返回不兼容
        }
        match self {
            SpdxExpression::Simple(dep_license) => {
                CompatibilityChecker::check(project_license, dep_license)
            }
            SpdxExpression::With(inner, _) => inner.is_compatible_with_inner(project_license, depth + 1),
            SpdxExpression::And(l, r) => {
                l.is_compatible_with_inner(project_license, depth + 1)
                    && r.is_compatible_with_inner(project_license, depth + 1)
            }
            SpdxExpression::Or(l, r) => {
                l.is_compatible_with_inner(project_license, depth + 1)
                    || r.is_compatible_with_inner(project_license, depth + 1)
            }
        }
    }
}

impl fmt::Display for SpdxExpression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpdxExpression::Simple(l) => write!(f, "{}", l),
            SpdxExpression::With(inner, exception) => write!(f, "{} WITH {}", inner, exception),
            SpdxExpression::And(l, r) => {
                // 如果子表达式是 OR，需要加括号
                let left = if matches!(l.as_ref(), SpdxExpression::Or(_, _)) {
                    format!("({})", l)
                } else {
                    format!("{}", l)
                };
                let right = if matches!(r.as_ref(), SpdxExpression::Or(_, _)) {
                    format!("({})", r)
                } else {
                    format!("{}", r)
                };
                write!(f, "{} AND {}", left, right)
            }
            SpdxExpression::Or(l, r) => write!(f, "{} OR {}", l, r),
        }
    }
}

/// 简化的兼容性检查（内部使用）
struct CompatibilityChecker;

impl CompatibilityChecker {
    fn check(project_license: &LicenseType, dep_license: &LicenseType) -> bool {
        // 与 core::checker 中的逻辑保持一致
        if project_license.is_permissive() {
            return !matches!(
                dep_license,
                LicenseType::Agpl3 | LicenseType::Gpl2 | LicenseType::Gpl3
            );
        }
        match project_license {
            LicenseType::Gpl2 | LicenseType::Gpl3 | LicenseType::Agpl3 => {
                // GPL-2.0 is incompatible with Apache-2.0 (patent clause)
                if dep_license.is_permissive() {
                    if matches!(project_license, LicenseType::Gpl2) {
                        return !matches!(dep_license, LicenseType::Apache2);
                    }
                    return true;
                }
                // MPL-2.0 is compatible with all GPL versions
                if matches!(dep_license, LicenseType::Mpl2) {
                    return true;
                }
                if matches!(project_license, LicenseType::Agpl3) {
                    return matches!(
                        dep_license,
                        LicenseType::Agpl3 | LicenseType::Gpl3 | LicenseType::Lgpl2 | LicenseType::Lgpl3
                    );
                }
                if matches!(project_license, LicenseType::Gpl3) {
                    return matches!(
                        dep_license,
                        LicenseType::Gpl3 | LicenseType::Lgpl2 | LicenseType::Lgpl3
                    );
                }
                if matches!(project_license, LicenseType::Gpl2) {
                    return matches!(dep_license, LicenseType::Gpl2 | LicenseType::Lgpl2);
                }
                false
            }
            LicenseType::Lgpl2 => {
                dep_license.is_permissive() || matches!(dep_license, LicenseType::Lgpl2 | LicenseType::Gpl2 | LicenseType::Mpl2)
            }
            LicenseType::Lgpl3 => {
                dep_license.is_permissive() || matches!(dep_license, LicenseType::Lgpl3 | LicenseType::Lgpl2 | LicenseType::Gpl3 | LicenseType::Mpl2)
            }
            _ => true,
        }
    }
}

// ============================================================================
// 解析错误
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum SpdxParseError {
    EmptyExpression,
    UnexpectedToken(String),
    UnmatchedParenthesis,
    MissingOperand(String),
    InvalidOperator(String),
}

impl fmt::Display for SpdxParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpdxParseError::EmptyExpression => write!(f, "Empty SPDX expression"),
            SpdxParseError::UnexpectedToken(t) => write!(f, "Unexpected token: '{}'", t),
            SpdxParseError::UnmatchedParenthesis => write!(f, "Unmatched parenthesis"),
            SpdxParseError::MissingOperand(op) => {
                write!(f, "Missing operand for operator '{}'", op)
            }
            SpdxParseError::InvalidOperator(op) => write!(f, "Invalid operator: '{}'", op),
        }
    }
}

impl std::error::Error for SpdxParseError {}

// ============================================================================
// 词法分析器
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// 许可证标识符（如 MIT, Apache-2.0, GPL-3.0-only）
    License(String),
    /// AND 关键字
    And,
    /// OR 关键字
    Or,
    /// WITH 关键字
    With,
    /// 左括号
    LParen,
    /// 右括号
    RParen,
}

fn tokenize(input: &str) -> Result<Vec<Token>, SpdxParseError> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();

    while let Some(&ch) = chars.peek() {
        match ch {
            ' ' | '\t' | '\n' | '\r' => {
                chars.next();
            }
            '(' => {
                tokens.push(Token::LParen);
                chars.next();
            }
            ')' => {
                tokens.push(Token::RParen);
                chars.next();
            }
            _ if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || ch == '_' || ch == '+' || ch == ':' || ch == '/' || ch == '@' => {
                let mut ident = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_ascii_alphanumeric()
                        || c == '.'
                        || c == '-'
                        || c == '_'
                        || c == '+'
                        || c == ':'
                        || c == '/'
                        || c == '@'
                    {
                        ident.push(c);
                        chars.next();
                    } else {
                        break;
                    }
                }
                match ident.to_uppercase().as_str() {
                    "AND" => tokens.push(Token::And),
                    "OR" => tokens.push(Token::Or),
                    "WITH" => tokens.push(Token::With),
                    _ => tokens.push(Token::License(ident)),
                }
            }
            _ => {
                return Err(SpdxParseError::UnexpectedToken(ch.to_string()));
            }
        }
    }

    Ok(tokens)
}

// ============================================================================
// 递归下降解析器
// ============================================================================

/// 优先级：WITH > AND > OR
/// 语法：
///   or_expr  = and_expr ('OR' and_expr)*
///   and_expr = with_expr ('AND' with_expr)*
///   with_expr = primary ('WITH' LICENSE)?
///   primary  = LICENSE | '(' or_expr ')'
const MAX_PARSE_DEPTH: usize = 128;

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0, depth: 0 }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn advance(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let tok = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(tok)
        } else {
            None
        }
    }

    fn current_token_text(&self) -> String {
        self.tokens
            .get(self.pos)
            .map(|t| format!("{:?}", t))
            .unwrap_or_else(|| "EOF".to_string())
    }

    /// or_expr = and_expr ('OR' and_expr)*
    fn parse_or(&mut self) -> Result<SpdxExpression, SpdxParseError> {
        let mut left = self.parse_and()?;
        while self.peek() == Some(&Token::Or) {
            self.advance();
            let right = self.parse_and()?;
            left = SpdxExpression::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    /// and_expr = with_expr ('AND' with_expr)*
    fn parse_and(&mut self) -> Result<SpdxExpression, SpdxParseError> {
        let mut left = self.parse_with()?;
        while self.peek() == Some(&Token::And) {
            self.advance();
            let right = self.parse_with()?;
            left = SpdxExpression::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    /// with_expr = primary ('WITH' LICENSE)?
    fn parse_with(&mut self) -> Result<SpdxExpression, SpdxParseError> {
        let primary = self.parse_primary()?;
        if self.peek() == Some(&Token::With) {
            self.advance();
            match self.advance() {
                Some(Token::License(exception)) => {
                    Ok(SpdxExpression::With(Box::new(primary), exception))
                }
                _ => Err(SpdxParseError::MissingOperand("WITH".to_string())),
            }
        } else {
            Ok(primary)
        }
    }

    /// primary = LICENSE | '(' or_expr ')'
    fn parse_primary(&mut self) -> Result<SpdxExpression, SpdxParseError> {
        match self.advance() {
            Some(Token::License(ident)) => Ok(SpdxExpression::Simple(LicenseType::from_str(&ident))),
            Some(Token::LParen) => {
                self.depth += 1;
                if self.depth > MAX_PARSE_DEPTH {
                    return Err(SpdxParseError::UnexpectedToken(
                        "Maximum nesting depth exceeded".into(),
                    ));
                }
                let expr = self.parse_or()?;
                self.depth -= 1;
                match self.advance() {
                    Some(Token::RParen) => Ok(expr),
                    _ => Err(SpdxParseError::UnmatchedParenthesis),
                }
            }
            Some(other) => Err(SpdxParseError::UnexpectedToken(format!("{:?}", other))),
            None => Err(SpdxParseError::EmptyExpression),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ======================================================================
    // 基础解析
    // ======================================================================

    #[test]
    fn test_parse_simple() {
        let expr = SpdxExpression::parse("MIT").unwrap();
        assert_eq!(expr, SpdxExpression::Simple(LicenseType::Mit));
    }

    #[test]
    fn test_parse_simple_with_hyphen() {
        let expr = SpdxExpression::parse("Apache-2.0").unwrap();
        assert_eq!(expr, SpdxExpression::Simple(LicenseType::Apache2));
    }

    #[test]
    fn test_parse_custom_license() {
        let expr = SpdxExpression::parse("WTFPL").unwrap();
        assert_eq!(
            expr,
            SpdxExpression::Simple(LicenseType::Custom("WTFPL".to_string()))
        );
    }

    // ======================================================================
    // OR 表达式
    // ======================================================================

    #[test]
    fn test_parse_or() {
        let expr = SpdxExpression::parse("MIT OR Apache-2.0").unwrap();
        assert_eq!(
            expr,
            SpdxExpression::Or(
                Box::new(SpdxExpression::Simple(LicenseType::Mit)),
                Box::new(SpdxExpression::Simple(LicenseType::Apache2)),
            )
        );
    }

    #[test]
    fn test_parse_triple_or() {
        let expr = SpdxExpression::parse("MIT OR Apache-2.0 OR BSD-3-Clause").unwrap();
        // 左结合：(MIT OR Apache-2.0) OR BSD-3-Clause
        assert!(matches!(expr, SpdxExpression::Or(_, _)));
        let licenses = expr.licenses();
        assert_eq!(licenses.len(), 3);
    }

    // ======================================================================
    // AND 表达式
    // ======================================================================

    #[test]
    fn test_parse_and() {
        let expr = SpdxExpression::parse("MIT AND Apache-2.0").unwrap();
        assert_eq!(
            expr,
            SpdxExpression::And(
                Box::new(SpdxExpression::Simple(LicenseType::Mit)),
                Box::new(SpdxExpression::Simple(LicenseType::Apache2)),
            )
        );
    }

    // ======================================================================
    // WITH 表达式
    // ======================================================================

    #[test]
    fn test_parse_with() {
        let expr = SpdxExpression::parse("MIT WITH LLVM-exception").unwrap();
        assert_eq!(
            expr,
            SpdxExpression::With(
                Box::new(SpdxExpression::Simple(LicenseType::Mit)),
                "LLVM-exception".to_string(),
            )
        );
    }

    // ======================================================================
    // 混合表达式
    // ======================================================================

    #[test]
    fn test_parse_or_and_precedence() {
        // AND 优先级高于 OR：MIT OR (Apache-2.0 AND BSD-3-Clause)
        let expr = SpdxExpression::parse("MIT OR Apache-2.0 AND BSD-3-Clause").unwrap();
        assert_eq!(
            expr,
            SpdxExpression::Or(
                Box::new(SpdxExpression::Simple(LicenseType::Mit)),
                Box::new(SpdxExpression::And(
                    Box::new(SpdxExpression::Simple(LicenseType::Apache2)),
                    Box::new(SpdxExpression::Simple(LicenseType::Bsd3)),
                )),
            )
        );
    }

    #[test]
    fn test_parse_with_and_precedence() {
        // WITH 优先级高于 AND：(MIT WITH LLVM-exception) AND Apache-2.0
        let expr = SpdxExpression::parse("MIT WITH LLVM-exception AND Apache-2.0").unwrap();
        assert_eq!(
            expr,
            SpdxExpression::And(
                Box::new(SpdxExpression::With(
                    Box::new(SpdxExpression::Simple(LicenseType::Mit)),
                    "LLVM-exception".to_string(),
                )),
                Box::new(SpdxExpression::Simple(LicenseType::Apache2)),
            )
        );
    }

    #[test]
    fn test_parse_parentheses() {
        let expr = SpdxExpression::parse("(MIT OR Apache-2.0) AND BSD-3-Clause").unwrap();
        assert_eq!(
            expr,
            SpdxExpression::And(
                Box::new(SpdxExpression::Or(
                    Box::new(SpdxExpression::Simple(LicenseType::Mit)),
                    Box::new(SpdxExpression::Simple(LicenseType::Apache2)),
                )),
                Box::new(SpdxExpression::Simple(LicenseType::Bsd3)),
            )
        );
    }

    #[test]
    fn test_parse_complex_expression() {
        let expr =
            SpdxExpression::parse("(MIT OR Apache-2.0) AND (BSD-2-Clause WITH LLVM-exception)")
                .unwrap();
        assert!(matches!(expr, SpdxExpression::And(_, _)));
        assert_eq!(expr.licenses().len(), 3);
    }

    // ======================================================================
    // Display
    // ======================================================================

    #[test]
    fn test_display_simple() {
        let expr = SpdxExpression::Simple(LicenseType::Mit);
        assert_eq!(format!("{}", expr), "MIT");
    }

    #[test]
    fn test_display_or() {
        let expr = SpdxExpression::parse("MIT OR Apache-2.0").unwrap();
        assert_eq!(format!("{}", expr), "MIT OR Apache-2.0");
    }

    #[test]
    fn test_display_with() {
        let expr = SpdxExpression::parse("MIT WITH LLVM-exception").unwrap();
        assert_eq!(format!("{}", expr), "MIT WITH LLVM-exception");
    }

    #[test]
    fn test_display_and_with_parentheses() {
        // OR 子表达式在 AND 中应加括号
        let expr = SpdxExpression::parse("(MIT OR Apache-2.0) AND BSD-3-Clause").unwrap();
        let display = format!("{}", expr);
        assert_eq!(display, "(MIT OR Apache-2.0) AND BSD-3-Clause");
    }

    // ======================================================================
    // 辅助方法
    // ======================================================================

    #[test]
    fn test_licenses_extraction() {
        let expr = SpdxExpression::parse("MIT OR GPL-3.0 OR Apache-2.0").unwrap();
        let licenses = expr.licenses();
        assert_eq!(licenses.len(), 3);
        assert!(licenses.contains(&&LicenseType::Mit));
        assert!(licenses.contains(&&LicenseType::Gpl3));
        assert!(licenses.contains(&&LicenseType::Apache2));
    }

    #[test]
    fn test_has_copyleft() {
        let expr1 = SpdxExpression::parse("MIT OR Apache-2.0").unwrap();
        assert!(!expr1.has_copyleft());

        let expr2 = SpdxExpression::parse("MIT OR GPL-3.0").unwrap();
        assert!(expr2.has_copyleft());
    }

    #[test]
    fn test_has_unknown() {
        let expr1 = SpdxExpression::parse("MIT").unwrap();
        assert!(!expr1.has_unknown());

        let expr2 = SpdxExpression::parse("MIT OR WTFPL").unwrap();
        assert!(expr2.has_unknown());
    }

    #[test]
    fn test_primary_license() {
        let expr = SpdxExpression::parse("MIT OR Apache-2.0").unwrap();
        assert_eq!(expr.primary_license(), LicenseType::Mit);
    }

    // ======================================================================
    // 兼容性检查
    // ======================================================================

    #[test]
    fn test_compatible_or_expression() {
        // MIT 项目可以用 MIT OR Apache-2.0 的依赖（至少一个兼容）
        let expr = SpdxExpression::parse("GPL-3.0 OR MIT").unwrap();
        assert!(expr.is_compatible_with(&LicenseType::Mit));
    }

    #[test]
    fn test_incompatible_or_expression() {
        // MIT 项目不能用 GPL-3.0 OR AGPL-3.0 的依赖
        let expr = SpdxExpression::parse("GPL-3.0 OR AGPL-3.0").unwrap();
        assert!(!expr.is_compatible_with(&LicenseType::Mit));
    }

    #[test]
    fn test_compatible_and_expression() {
        // MIT 项目可以用 MIT AND Apache-2.0 的依赖（两个都兼容）
        let expr = SpdxExpression::parse("MIT AND Apache-2.0").unwrap();
        assert!(expr.is_compatible_with(&LicenseType::Mit));
    }

    #[test]
    fn test_incompatible_and_expression() {
        // MIT 项目不能用 MIT AND GPL-3.0 的依赖（GPL-3.0 不兼容）
        let expr = SpdxExpression::parse("MIT AND GPL-3.0").unwrap();
        assert!(!expr.is_compatible_with(&LicenseType::Mit));
    }

    #[test]
    fn test_with_expression_compatibility() {
        let expr = SpdxExpression::parse("MIT WITH LLVM-exception").unwrap();
        assert!(expr.is_compatible_with(&LicenseType::Mit));
    }

    #[test]
    fn test_complex_compatibility() {
        // (MIT OR Apache-2.0) AND BSD-3-Clause — 对 MIT 项目兼容
        let expr = SpdxExpression::parse("(MIT OR Apache-2.0) AND BSD-3-Clause").unwrap();
        assert!(expr.is_compatible_with(&LicenseType::Mit));
    }

    // ======================================================================
    // 错误处理
    // ======================================================================

    #[test]
    fn test_empty_expression() {
        assert!(SpdxExpression::parse("").is_err());
        assert!(SpdxExpression::parse("  ").is_err());
    }

    #[test]
    fn test_unmatched_parenthesis() {
        assert!(SpdxExpression::parse("(MIT").is_err());
        assert!(SpdxExpression::parse("MIT)").is_err());
    }

    #[test]
    fn test_trailing_operator() {
        assert!(SpdxExpression::parse("MIT OR").is_err());
        assert!(SpdxExpression::parse("MIT AND").is_err());
    }

    #[test]
    fn test_missing_with_exception() {
        assert!(SpdxExpression::parse("MIT WITH").is_err());
    }

    // ======================================================================
    // 真实世界 SPDX 表达式
    // ======================================================================

    #[test]
    fn test_real_world_dual_license() {
        // Rust crate 常见的双许可
        let expr = SpdxExpression::parse("MIT OR Apache-2.0").unwrap();
        assert!(expr.is_compatible_with(&LicenseType::Mit));
        assert!(expr.is_compatible_with(&LicenseType::Apache2));
        // OR 表达式：GPL-2.0 项目可以选择 MIT，所以兼容
        assert!(expr.is_compatible_with(&LicenseType::Gpl2));
    }

    #[test]
    fn test_real_world_dual_license_all_incompatible() {
        // 两个都是强 copyleft 的 OR 表达式
        let expr = SpdxExpression::parse("GPL-3.0 OR AGPL-3.0").unwrap();
        // MIT 项目无法使用 GPL-3.0 或 AGPL-3.0
        assert!(!expr.is_compatible_with(&LicenseType::Mit));
    }

    #[test]
    fn test_real_world_llvm_exception() {
        let expr = SpdxExpression::parse("Apache-2.0 WITH LLVM-exception").unwrap();
        assert!(expr.is_compatible_with(&LicenseType::Mit));
        assert_eq!(expr.primary_license(), LicenseType::Apache2);
    }

    #[test]
    fn test_real_world_complex() {
        // 类似 Node.js 的复杂许可
        let expr = SpdxExpression::parse("(MIT OR Apache-2.0) AND (BSD-2-Clause OR ISC)").unwrap();
        assert!(expr.is_compatible_with(&LicenseType::Mit));
        assert_eq!(expr.licenses().len(), 4);
    }

    #[test]
    fn test_spdx_gpl3_only_variant() {
        let expr = SpdxExpression::parse("GPL-3.0-only").unwrap();
        assert_eq!(expr, SpdxExpression::Simple(LicenseType::Gpl3));
    }

    #[test]
    fn test_spdx_case_insensitive_operators() {
        // SPDX 标准中操作符必须大写，但我们应该容错处理
        let expr = SpdxExpression::parse("MIT or Apache-2.0").unwrap();
        assert!(matches!(expr, SpdxExpression::Or(_, _)));
    }

    #[test]
    fn test_spdx_deep_nesting_rejected() {
        // 构造 200 层嵌套括号（超过 MAX_PARSE_DEPTH=128）
        let nested = "(".repeat(200) + "MIT" + &")".repeat(200);
        let result = SpdxExpression::parse(&nested);
        assert!(result.is_err(), "Deeply nested expression should be rejected");
    }

    #[test]
    fn test_spdx_reasonable_nesting_accepted() {
        // 合理深度的嵌套应正常解析
        let nested = "(".repeat(50) + "MIT" + &")".repeat(50);
        let result = SpdxExpression::parse(&nested);
        assert!(result.is_ok());
    }
}
