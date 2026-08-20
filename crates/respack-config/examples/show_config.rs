//! 读取示例 RON 配置，并以适合人阅读的格式打印配置内容。

use std::path::PathBuf;

use owo_colors::OwoColorize;
use respack_config::Config;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config-template.ron");
    let config = Config::load(&path)?;

    println!("{}", "respack 配置示例".bold().cyan());
    println!("{}", "────────────────────────".dimmed());
    println!("{} {}", "配置文件".bold().blue(), path.display().dimmed());
    println!();

    println!("{}", "归档设置".bold().yellow());
    println!(
        "  {} {}",
        "输出目录".bold(),
        config.archive.display().green()
    );
    println!(
        "  {} {} 字节 {}",
        "切片大小".bold(),
        config.chunk_size.to_string().green(),
        "(40 MiB)".dimmed()
    );
    println!();

    println!("{}", "密钥设置（已脱敏）".bold().yellow());
    println!("  {} {}", "本地文件".bold(), mask_key(&config.keys.file));
    println!("  {} {}", "索引文件".bold(), mask_key(&config.keys.index));
    println!("  {} {}", "归档数据".bold(), mask_key(&config.keys.archive));
    println!();

    println!("{}", "输入目录".bold().yellow());
    for (index, input) in config.inputs.iter().enumerate() {
        println!(
            "  {} {}",
            format!("{}.", index + 1).bold().blue(),
            input.display().green(),
        );
    }

    Ok(())
}

/// 只显示密钥首尾字符，避免示例输出完整密钥。
fn mask_key(key: &str) -> String {
    let prefix = key.get(..4).unwrap_or_default();
    let suffix = key.get(key.len().saturating_sub(4)..).unwrap_or_default();
    format!("{}...{}", prefix.bold().red(), suffix.bold().red())
}
