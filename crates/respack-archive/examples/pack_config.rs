//! 使用子 crate 根目录下的 RON 配置打包 assets 和 data 目录。

use std::{env, path::PathBuf};

use owo_colors::OwoColorize;
use respack_archive::{PackReport, pack_from_config};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    env::set_current_dir(&crate_root)?;

    let config_path = crate_root.join("config-template.ron");
    let report = pack_from_config(&config_path)?;

    println!("{}", "respack-archive 打包示例".bold().cyan());
    println!("{}", "────────────────────────".dimmed());
    println!("{} {}", "配置文件".bold().blue(), config_path.display());
    println!();
    print_report(&report);
    println!();
    println!("{}", "归档生成完成".bold().green());

    Ok(())
}

/// 以适合终端阅读的形式打印归档报告。
fn print_report(report: &PackReport) {
    println!("{}", "打包统计".bold().yellow());
    println!(
        "  {} {}",
        "文件数量".bold(),
        report.files.to_string().green()
    );
    println!(
        "  {} {}",
        "数据块数量".bold(),
        report.blocks.to_string().green()
    );
    println!(
        "  {} {} 字节",
        "原始大小".bold(),
        report.original_bytes.to_string().green()
    );
    println!(
        "  {} {} 字节",
        "块文件大小".bold(),
        report.compressed_bytes.to_string().green()
    );
}
