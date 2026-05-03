use anyhow::Result;
use colored::Colorize;
use std::fs;
use std::process::Command;

const PRE_COMMIT_HOOK: &str = r#"#!/bin/sh
# slicense pre-commit hook
# Automatically checks license compatibility before committing

echo "🔍 Running license check..."
slicense check --ci
if [ $? -ne 0 ]; then
    echo "❌ License check failed. Commit aborted."
    echo "Run 'slicense check' for details."
    exit 1
fi
echo "✅ License check passed."
"#;

pub struct HooksManager {
    project_path: std::path::PathBuf,
}

impl HooksManager {
    pub fn new(project_path: std::path::PathBuf) -> Self {
        Self { project_path }
    }

    pub fn install(&self) -> Result<()> {
        let hooks_dir = self.get_hooks_dir()?;
        let pre_commit_path = hooks_dir.join("pre-commit");

        if pre_commit_path.exists() {
            let content = fs::read_to_string(&pre_commit_path)?;
            if content.contains("slicense") {
                println!("{}", "slicense hook already installed.".yellow());
                return Ok(());
            }
            // 追加到现有 hook
            let mut new_content = content;
            if !new_content.ends_with('\n') {
                new_content.push('\n');
            }
            new_content.push_str(PRE_COMMIT_HOOK);
            fs::write(&pre_commit_path, new_content)?;
        } else {
            fs::write(&pre_commit_path, PRE_COMMIT_HOOK)?;
        }

        // 设置可执行权限 (Unix)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&pre_commit_path)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&pre_commit_path, perms)?;
        }

        println!("{}", "✓ slicense pre-commit hook installed!".green().bold());
        println!("  Location: {}", pre_commit_path.display());
        println!();
        println!("The hook will run 'slicense check --ci' before each commit.");
        println!("To skip: git commit --no-verify");

        Ok(())
    }

    pub fn uninstall(&self) -> Result<()> {
        let hooks_dir = self.get_hooks_dir()?;
        let pre_commit_path = hooks_dir.join("pre-commit");

        if !pre_commit_path.exists() {
            println!("{}", "No pre-commit hook found.".yellow());
            return Ok(());
        }

        let content = fs::read_to_string(&pre_commit_path)?;

        if content.contains("slicense") {
            if content.trim() == PRE_COMMIT_HOOK.trim() {
                // 整个文件就是 slicense hook，直接删除
                fs::remove_file(&pre_commit_path)?;
            } else {
                // 移除 slicense 部分
                let new_content = content.replace(PRE_COMMIT_HOOK, "");
                if new_content.trim().is_empty() {
                    fs::remove_file(&pre_commit_path)?;
                } else {
                    fs::write(&pre_commit_path, new_content)?;
                }
            }
            println!("{}", "✓ slicense pre-commit hook removed!".green().bold());
        } else {
            println!("{}", "No slicense hook found in pre-commit.".yellow());
        }

        Ok(())
    }

    pub fn run(&self) -> Result<()> {
        println!("{}", "Running license check (simulating pre-commit hook)...".bold());

        let status = Command::new("slicense")
            .arg("check")
            .arg("--ci")
            .arg(&self.project_path)
            .status();

        match status {
            Ok(s) if s.success() => {
                println!("{}", "✅ License check passed!".green().bold());
                Ok(())
            }
            Ok(s) => {
                anyhow::bail!("License check failed with exit code: {}", s.code().unwrap_or(1));
            }
            Err(e) => {
                // 回退到直接调用
                println!("{}: {}", "Note".yellow(), e);
                println!("Make sure 'slicense' is in your PATH.");
                anyhow::bail!("Failed to run slicense check");
            }
        }
    }

    fn get_hooks_dir(&self) -> Result<std::path::PathBuf> {
        // 查找 .git 目录
        let git_dir = self.project_path.join(".git");
        if !git_dir.exists() {
            anyhow::bail!(
                "Not a git repository (no .git directory found at {:?})",
                self.project_path
            );
        }
        let hooks_dir = git_dir.join("hooks");
        fs::create_dir_all(&hooks_dir)?;
        Ok(hooks_dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_install_and_uninstall_hook() {
        let temp_dir = TempDir::new().unwrap();
        let git_dir = temp_dir.path().join(".git").join("hooks");
        fs::create_dir_all(&git_dir).unwrap();

        let hooks = HooksManager::new(temp_dir.path().to_path_buf());

        // 安装
        hooks.install().unwrap();
        let hook_path = git_dir.join("pre-commit");
        assert!(hook_path.exists());
        let content = fs::read_to_string(&hook_path).unwrap();
        assert!(content.contains("slicense"));

        // 卸载
        hooks.uninstall().unwrap();
        assert!(!hook_path.exists());
    }

    #[test]
    fn test_install_no_overwrite_existing_hook() {
        let temp_dir = TempDir::new().unwrap();
        let git_dir = temp_dir.path().join(".git").join("hooks");
        fs::create_dir_all(&git_dir).unwrap();

        // 写入一个现有的 hook
        let existing = "#!/bin/sh\necho 'existing hook'\n";
        fs::write(git_dir.join("pre-commit"), existing).unwrap();

        let hooks = HooksManager::new(temp_dir.path().to_path_buf());
        hooks.install().unwrap();

        let content = fs::read_to_string(git_dir.join("pre-commit")).unwrap();
        assert!(content.contains("existing hook"));
        assert!(content.contains("slicense"));
    }

    #[test]
    fn test_no_git_dir() {
        let temp_dir = TempDir::new().unwrap();
        let hooks = HooksManager::new(temp_dir.path().to_path_buf());
        assert!(hooks.install().is_err());
    }
}
