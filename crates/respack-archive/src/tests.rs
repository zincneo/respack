use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use lz4_flex::compress_prepend_size;
use respack_config::{Config, ConfigError, MAX_CHUNK_SIZE, MIN_CHUNK_SIZE};
use respack_crypto::encrypt;

use super::{Archive, BlockPart, Error, Index, ResourceEntry, pack, pack_from_config};

const FILE_KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
const INDEX_KEY: &str = "1111222233334444555566667777888811112222333344445555666677778888";
const ARCHIVE_KEY: &str = "2222333344445555666677778888999922223333444455556666777788889999";
const MAGIC: &str = "72737061636b7631";

fn temp_dir(name: &str) -> PathBuf {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("系统时间应该有效")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("respack-archive-{name}-{timestamp}"));
    fs::create_dir_all(&path).expect("测试临时目录应该创建成功");
    path
}

fn remove_dir(path: &Path) {
    fs::remove_dir_all(path).expect("测试临时目录应该清理成功");
}

fn config(archive: &Path, input: &Path) -> Config {
    Config::from_ron(&format!(
        r#"(
            archive: "{}",
            chunk_size: {MIN_CHUNK_SIZE},
            keys: (
                file: "{FILE_KEY}",
                index: "{INDEX_KEY}",
                archive: "{ARCHIVE_KEY}",
            ),
            crypto: (
                magic: "{MAGIC}",
            ),
            inputs: ["{}"],
        )"#,
        archive.display(),
        input.display(),
    ))
    .expect("测试配置应该合法")
}

fn write_index(root: &Path, config: &Config, index: &Index) {
    let encoded = bincode::serialize(index).expect("测试索引应该序列化成功");
    let encrypted =
        encrypt(&config.keys.index, &config.crypto.magic, &encoded).expect("测试索引应该加密成功");
    fs::write(root.join("respack.index"), encrypted).expect("测试索引应该写入成功");
}

fn write_block(root: &Path, config: &Config, block: u64, content: &[u8]) {
    let compressed = compress_prepend_size(content);
    let encrypted = encrypt(&config.keys.archive, &config.crypto.magic, &compressed)
        .expect("测试数据块应该加密成功");
    fs::write(root.join(format!("respack-{block:03}.bin")), encrypted)
        .expect("测试数据块应该写入成功");
}

#[test]
/// 测试多个输入文件可以共同填充一个数据块，并能按索引恢复原始内容。
fn packs_and_reads_multiple_files_in_one_block() {
    let root = temp_dir("valid");
    let input = root.join("assets");
    fs::create_dir_all(&input).unwrap();
    fs::write(input.join("a.txt"), b"alpha").unwrap();
    fs::write(input.join("b.txt"), b"beta").unwrap();
    let archive_root = root.join("pack");
    let config = config(&archive_root, &input);

    let report = pack(&config).expect("合法输入应该打包成功");
    let archive = Archive::open(&archive_root, &config).expect("生成的归档应该可以打开");

    assert_eq!(report.files, 2);
    assert_eq!(report.blocks, 1);
    assert_eq!(
        archive.read(input.join("a.txt")).unwrap(),
        Some(b"alpha".to_vec())
    );
    assert_eq!(
        archive.read(input.join("b.txt")).unwrap(),
        Some(b"beta".to_vec())
    );
    assert_eq!(archive.read(input.join("missing.txt")).unwrap(), None);

    remove_dir(&root);
}

#[test]
/// 测试单个大文件跨越多个数据块时，索引可以拼接出完整文件。
fn reads_file_spanning_multiple_blocks() {
    let root = temp_dir("large-file");
    let input = root.join("assets");
    fs::create_dir_all(&input).unwrap();
    let content = vec![b'x'; MIN_CHUNK_SIZE as usize + 1];
    fs::write(input.join("large.bin"), &content).unwrap();
    let archive_root = root.join("pack");
    let config = config(&archive_root, &input);

    let report = pack(&config).expect("大文件应该打包成功");
    let archive = Archive::open(&archive_root, &config).expect("生成的归档应该可以打开");

    assert_eq!(report.blocks, 2);
    assert_eq!(
        archive.read(input.join("large.bin")).unwrap(),
        Some(content)
    );

    remove_dir(&root);
}

#[test]
/// 测试通过不存在的 RON 文件打包时返回配置读取错误。
fn rejects_missing_config_file() {
    let error = pack_from_config("this-config-file-does-not-exist.ron")
        .expect_err("不存在的配置文件应该打包失败");

    assert!(matches!(error, Error::Config(ConfigError::Read { .. })));
}

#[test]
/// 测试输入目录不存在时，递归扫描返回 Walk 错误。
fn rejects_missing_input_directory() {
    let root = temp_dir("missing-input");
    let input = root.join("missing");
    let config = config(&root.join("pack"), &input);

    let error = pack(&config).expect_err("不存在的输入目录应该打包失败");
    assert!(matches!(error, Error::Walk { .. }));

    remove_dir(&root);
}

#[test]
/// 测试多个输入目录映射到相同逻辑路径时返回重复路径错误。
fn rejects_duplicate_logical_path() {
    let root = temp_dir("duplicate");
    let input = root.join("assets");
    fs::create_dir_all(&input).unwrap();
    fs::write(input.join("same.txt"), b"same").unwrap();
    let mut config = config(&root.join("pack"), &input);
    config.inputs.push(input.clone());

    let error = pack(&config).expect_err("重复输入目录应该打包失败");
    assert!(matches!(error, Error::DuplicatePath { .. }));

    remove_dir(&root);
}

#[test]
/// 测试归档输出路径已经是普通文件时返回创建目录错误。
fn rejects_archive_path_that_is_file() {
    let root = temp_dir("archive-file");
    let input = root.join("assets");
    fs::create_dir_all(&input).unwrap();
    fs::write(input.join("file.txt"), b"content").unwrap();
    let archive_root = root.join("pack");
    fs::write(&archive_root, b"not a directory").unwrap();
    let config = config(&archive_root, &input);

    let error = pack(&config).expect_err("归档路径是文件时应该打包失败");
    assert!(matches!(error, Error::CreateDirectory { .. }));

    remove_dir(&root);
}

#[test]
/// 测试数据块输出路径被目录占用时返回写入错误。
fn rejects_block_output_that_is_directory() {
    let root = temp_dir("block-write");
    let input = root.join("assets");
    let archive_root = root.join("pack");
    fs::create_dir_all(&input).unwrap();
    fs::create_dir_all(archive_root.join("respack-000.bin")).unwrap();
    fs::write(input.join("file.txt"), b"content").unwrap();
    let config = config(&archive_root, &input);

    let error = pack(&config).expect_err("数据块输出被目录占用时应该失败");
    assert!(matches!(error, Error::Write { .. }));

    remove_dir(&root);
}

#[test]
/// 测试索引输出路径被目录占用时返回写入错误。
fn rejects_index_output_that_is_directory() {
    let root = temp_dir("index-write");
    let input = root.join("assets");
    let archive_root = root.join("pack");
    fs::create_dir_all(&input).unwrap();
    fs::create_dir_all(archive_root.join("respack.index")).unwrap();
    fs::write(input.join("empty.txt"), b"").unwrap();
    let config = config(&archive_root, &input);

    let error = pack(&config).expect_err("索引输出被目录占用时应该失败");
    assert!(matches!(error, Error::Write { .. }));

    remove_dir(&root);
}

#[test]
/// 测试资源包缺少索引文件时，打开操作返回索引读取错误。
fn rejects_missing_index() {
    let root = temp_dir("missing-index");
    let input = root.join("assets");
    fs::create_dir_all(&input).unwrap();
    let config = config(&root, &input);

    let error = Archive::open(&root, &config).expect_err("缺少索引的归档应该打开失败");
    assert!(matches!(error, Error::ReadIndex { .. }));

    remove_dir(&root);
}

#[test]
/// 测试索引密文被修改或使用错误密钥时，打开操作返回索引解密错误。
fn rejects_invalid_index_ciphertext() {
    let root = temp_dir("invalid-index-cipher");
    let input = root.join("assets");
    fs::create_dir_all(&input).unwrap();
    fs::write(root.join("respack.index"), [0_u8; 64]).unwrap();
    let config = config(&root, &input);

    let error = Archive::open(&root, &config).expect_err("错误索引密文应该打开失败");
    assert!(matches!(error, Error::DecryptIndex(_)));

    remove_dir(&root);
}

#[test]
/// 测试索引解密成功但内容不是合法序列化数据时返回反序列化错误。
fn rejects_invalid_serialized_index() {
    let root = temp_dir("invalid-index-format");
    let input = root.join("assets");
    fs::create_dir_all(&input).unwrap();
    let config = config(&root, &input);
    let encrypted = encrypt(&config.keys.index, &config.crypto.magic, b"not an index")
        .expect("测试索引应该加密成功");
    fs::write(root.join("respack.index"), encrypted).unwrap();

    let error = Archive::open(&root, &config).expect_err("错误索引格式应该打开失败");
    assert!(matches!(error, Error::DeserializeIndex(_)));

    remove_dir(&root);
}

#[test]
/// 测试索引指向不存在的数据块时返回数据块读取错误。
fn rejects_missing_block() {
    let root = temp_dir("missing-block");
    let input = root.join("assets");
    fs::create_dir_all(&input).unwrap();
    let config = config(&root, &input);
    let mut index = Index::default();
    index.files.insert(
        "assets/file.txt".to_owned(),
        ResourceEntry {
            size: 1,
            parts: vec![BlockPart {
                block: 0,
                offset: 0,
                length: 1,
            }],
        },
    );
    write_index(&root, &config, &index);
    let archive = Archive::open(&root, &config).unwrap();

    let error = archive
        .read("assets/file.txt")
        .expect_err("缺少数据块应该读取失败");
    assert!(matches!(error, Error::ReadBlock { block: 0, .. }));

    remove_dir(&root);
}

#[test]
/// 测试数据块密文被修改时返回数据块解密错误。
fn rejects_invalid_block_ciphertext() {
    let root = temp_dir("invalid-block-cipher");
    let input = root.join("assets");
    fs::create_dir_all(&input).unwrap();
    let config = config(&root, &input);
    let mut index = Index::default();
    index.files.insert(
        "assets/file.txt".to_owned(),
        ResourceEntry {
            size: 1,
            parts: vec![BlockPart {
                block: 0,
                offset: 0,
                length: 1,
            }],
        },
    );
    write_index(&root, &config, &index);
    fs::write(root.join("respack-000.bin"), [0_u8; 64]).unwrap();
    let archive = Archive::open(&root, &config).unwrap();

    let error = archive
        .read("assets/file.txt")
        .expect_err("错误数据块密文应该读取失败");
    assert!(matches!(error, Error::DecryptBlock { block: 0, .. }));

    remove_dir(&root);
}

#[test]
/// 测试数据块解密成功但内容不是合法 LZ4 数据时返回解压错误。
fn rejects_invalid_compressed_block() {
    let root = temp_dir("invalid-block-compression");
    let input = root.join("assets");
    fs::create_dir_all(&input).unwrap();
    let config = config(&root, &input);
    let mut index = Index::default();
    index.files.insert(
        "assets/file.txt".to_owned(),
        ResourceEntry {
            size: 1,
            parts: vec![BlockPart {
                block: 0,
                offset: 0,
                length: 1,
            }],
        },
    );
    write_index(&root, &config, &index);
    let encrypted = encrypt(&config.keys.archive, &config.crypto.magic, b"not lz4")
        .expect("测试数据块应该加密成功");
    fs::write(root.join("respack-000.bin"), encrypted).unwrap();
    let archive = Archive::open(&root, &config).unwrap();

    let error = archive
        .read("assets/file.txt")
        .expect_err("错误压缩数据应该读取失败");
    assert!(matches!(error, Error::DecompressBlock { block: 0, .. }));

    remove_dir(&root);
}

#[test]
/// 测试索引中的偏移和长度超出数据块范围时返回范围错误。
fn rejects_invalid_block_part() {
    let root = temp_dir("invalid-block-part");
    let input = root.join("assets");
    fs::create_dir_all(&input).unwrap();
    let config = config(&root, &input);
    let mut index = Index::default();
    index.files.insert(
        "assets/file.txt".to_owned(),
        ResourceEntry {
            size: 2,
            parts: vec![BlockPart {
                block: 0,
                offset: 1,
                length: 2,
            }],
        },
    );
    write_index(&root, &config, &index);
    write_block(&root, &config, 0, b"x");
    let archive = Archive::open(&root, &config).unwrap();

    let error = archive
        .read("assets/file.txt")
        .expect_err("错误数据范围应该读取失败");
    assert!(matches!(error, Error::InvalidPart { .. }));

    remove_dir(&root);
}

#[test]
/// 测试配置中的切片大小边界常量仍符合归档 crate 使用的范围。
fn accepts_configured_chunk_size_boundaries() {
    assert!(MIN_CHUNK_SIZE < MAX_CHUNK_SIZE);
}
