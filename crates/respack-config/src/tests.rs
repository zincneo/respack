use std::path::PathBuf;

use super::{Config, ConfigError, MAX_CHUNK_SIZE, MIN_CHUNK_SIZE};

const FILE_KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
const INDEX_KEY: &str = "1111222233334444555566667777888811112222333344445555666677778888";
const ARCHIVE_KEY: &str = "2222333344445555666677778888999922223333444455556666777788889999";
const MAGIC: &str = "72737061636b7631";

fn valid_ron() -> String {
    format!(
        r#"(
            archive: "resource-pack",
            chunk_size: {MIN_CHUNK_SIZE},
            keys: (
                file: "{FILE_KEY}",
                index: "{INDEX_KEY}",
                archive: "{ARCHIVE_KEY}",
            ),
            crypto: (
                magic: "{MAGIC}",
            ),
            inputs: ["assets", "data"],
        )"#
    )
}

#[test]
/// 测试完整且合法的配置可以被解析，并且所有字段都能得到预期值。
fn parses_valid_config() {
    let config = Config::from_ron(&valid_ron()).expect("合法配置应该解析成功");

    assert_eq!(config.archive, PathBuf::from("resource-pack"));
    assert_eq!(config.chunk_size, MIN_CHUNK_SIZE);
    assert_eq!(config.keys.file.to_string(), FILE_KEY);
    assert_eq!(config.keys.index.to_string(), INDEX_KEY);
    assert_eq!(config.keys.archive.to_string(), ARCHIVE_KEY);
    assert_eq!(config.crypto.magic.to_string(), MAGIC);
    assert_eq!(
        config.inputs,
        [PathBuf::from("assets"), PathBuf::from("data")]
    );
}

#[test]
/// 测试配置文件路径不存在时，读取操作返回文件读取错误。
fn rejects_missing_config_file() {
    let path = std::env::temp_dir().join(format!(
        "respack-config-missing-{}-{}.ron",
        std::process::id(),
        std::thread::current().name().unwrap_or("test")
    ));

    let error = Config::load(path).expect_err("不存在的配置文件应该读取失败");
    assert!(matches!(error, ConfigError::Read { .. }));
}

#[test]
/// 测试 RON 文本语法损坏时，解析操作返回 RON 解析错误。
fn rejects_invalid_ron_syntax() {
    let error =
        Config::from_ron("(archive: \"resource-pack\"").expect_err("损坏的 RON 应该解析失败");

    assert!(matches!(error, ConfigError::Parse(_)));
}

#[test]
/// 测试归档输出路径为空时，配置校验返回归档路径错误。
fn rejects_empty_archive_path() {
    let ron = valid_ron().replace("archive: \"resource-pack\"", "archive: \"\"");
    let error = Config::from_ron(&ron).expect_err("空归档路径应该校验失败");

    assert!(matches!(error, ConfigError::EmptyArchivePath));
}

#[test]
/// 测试切片大小低于 10 MiB 时，配置校验返回切片大小错误。
fn rejects_chunk_size_below_minimum() {
    let ron = valid_ron().replace(
        &format!("chunk_size: {MIN_CHUNK_SIZE}"),
        &format!("chunk_size: {}", MIN_CHUNK_SIZE - 1),
    );
    let error = Config::from_ron(&ron).expect_err("过小的切片大小应该校验失败");

    assert!(matches!(error, ConfigError::InvalidChunkSize));
}

#[test]
/// 测试切片大小高于 2 GiB 时，配置校验返回切片大小错误。
fn rejects_chunk_size_above_maximum() {
    let ron = valid_ron().replace(
        &format!("chunk_size: {MIN_CHUNK_SIZE}"),
        &format!("chunk_size: {}", MAX_CHUNK_SIZE + 1),
    );
    let error = Config::from_ron(&ron).expect_err("过大的切片大小应该校验失败");

    assert!(matches!(error, ConfigError::InvalidChunkSize));
}

#[test]
/// 测试输入目录列表为空时，配置校验返回无输入目录错误。
fn rejects_empty_inputs() {
    let ron = valid_ron().replace("inputs: [\"assets\", \"data\"]", "inputs: []");
    let error = Config::from_ron(&ron).expect_err("没有输入目录应该校验失败");

    assert!(matches!(error, ConfigError::NoInputs));
}

#[test]
/// 测试输入目录路径为空字符串时，配置校验返回输入路径错误。
fn rejects_empty_input_path() {
    let ron = valid_ron().replace("inputs: [\"assets\", \"data\"]", "inputs: [\"\"]");
    let error = Config::from_ron(&ron).expect_err("空输入目录应该校验失败");

    assert!(matches!(error, ConfigError::EmptyInputPath { index: 0 }));
}

#[test]
/// 测试本地文件密钥长度或字符格式错误时，配置校验返回 file 密钥错误。
fn rejects_invalid_file_key() {
    let ron = valid_ron().replace(FILE_KEY, "not-a-64-character-hex-key");
    let error = Config::from_ron(&ron).expect_err("错误的 file 密钥应该校验失败");

    assert!(matches!(
        error,
        ConfigError::InvalidKey { name: "file", .. }
    ));
}

#[test]
/// 测试索引文件密钥长度或字符格式错误时，配置校验返回 index 密钥错误。
fn rejects_invalid_index_key() {
    let ron = valid_ron().replace(INDEX_KEY, "not-a-64-character-hex-key");
    let error = Config::from_ron(&ron).expect_err("错误的 index 密钥应该校验失败");

    assert!(matches!(
        error,
        ConfigError::InvalidKey { name: "index", .. }
    ));
}

#[test]
/// 测试归档数据密钥长度或字符格式错误时，配置校验返回 archive 密钥错误。
fn rejects_invalid_archive_key() {
    let ron = valid_ron().replace(ARCHIVE_KEY, "not-a-64-character-hex-key");
    let error = Config::from_ron(&ron).expect_err("错误的 archive 密钥应该校验失败");

    assert!(matches!(
        error,
        ConfigError::InvalidKey {
            name: "archive",
            ..
        }
    ));
}

#[test]
/// 测试加解密格式标识为空或格式错误时，配置校验返回格式标识错误。
fn rejects_invalid_magic() {
    let ron = valid_ron().replace(&format!("magic: \"{MAGIC}\""), "magic: \"\"");
    let error = Config::from_ron(&ron).expect_err("错误的格式标识应该校验失败");

    assert!(matches!(error, ConfigError::InvalidMagic { .. }));
}
