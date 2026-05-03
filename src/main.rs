use slicense::cli::Cli;
use slicense::i18n;
use clap::Parser;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // 尝试从配置加载语言设置
    let lang = slicense::config::SlicenseConfig::load(&std::path::PathBuf::from("."))
        .ok()
        .and_then(|c| c.language)
        .unwrap_or_else(|| "en".to_string());
    i18n::init(&lang);

    let cli = Cli::parse();
    slicense::cli::run(cli).await
}
