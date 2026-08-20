//! 演示使用 `respack-crypto` 加密和解密一段字符串。

use owo_colors::OwoColorize;
use respack_crypto::{Key, Magic, decrypt, encrypt};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let key = Key::from_hex("00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff")?;
    let magic = Magic::from_hex("72737061636b7631")?;
    let plaintext = "respack crypto 示例：资源内容需要被安全保护。";

    let first_ciphertext = encrypt(&key, &magic, plaintext.as_bytes())?;
    let second_ciphertext = encrypt(&key, &magic, plaintext.as_bytes())?;
    let decrypted = decrypt(&key, &magic, &first_ciphertext)?;
    let decrypted = String::from_utf8(decrypted)?;

    println!("{}", "respack-crypto 加解密示例".bold().cyan());
    println!("{}", "────────────────────────".dimmed());
    println!();

    println!("{}", "加密配置".bold().yellow());
    println!("  {} {}", "Key".bold(), key.to_string().red());
    println!("  {} {}", "Magic".bold(), magic.to_string().magenta());
    println!();

    println!("{}", "数据流程".bold().yellow());
    println!("  {} {}", "加密前".bold(), plaintext.green());
    print_bytes("第一次加密后 Vec<u8>", &first_ciphertext);
    print_bytes("第二次加密后 Vec<u8>", &second_ciphertext);
    println!(
        "  {} {}",
        "两次密文不同".bold(),
        (first_ciphertext != second_ciphertext).to_string().yellow()
    );
    println!("  {} {}", "解密后".bold(), decrypted.green());

    Ok(())
}

/// 按每行 10 个字节、每个数字 3 位右对齐的格式打印字节数组。
fn print_bytes(label: &str, bytes: &[u8]) {
    println!("  {}", label.bold());

    for chunk in bytes.chunks(10) {
        let values = chunk
            .iter()
            .map(|value| format!("{value:>3}"))
            .collect::<Vec<_>>()
            .join("  ");
        println!("    [{}]", values.blue());
    }
}
