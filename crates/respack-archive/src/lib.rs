//! 资源归档打包功能。
//!
//! 本 crate 将多个输入目录中的文件按总原始大小填充到数据块，
//! 再对每个数据块统一进行 LZ4 压缩和加密。

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use lz4_flex::{compress_prepend_size, decompress_size_prepended};
use respack_config::Config;
use respack_crypto::{Error as CryptoError, encrypt};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use walkdir::WalkDir;

#[cfg(test)]
mod tests;

const INDEX_FILE: &str = "respack.index";

/// 根据 RON 配置生成资源归档。
pub fn pack_from_config(path: impl AsRef<Path>) -> Result<PackReport, Error> {
    let config = Config::load(path)?;
    pack(&config)
}

/// 已生成资源包的只读访问器。
#[derive(Debug)]
pub struct Archive {
    root: PathBuf,
    index: Index,
    archive_key: respack_crypto::Key,
    magic: respack_crypto::Magic,
}

impl Archive {
    /// 从资源包根目录加载并解密索引。
    pub fn open(root: impl AsRef<Path>, config: &Config) -> Result<Self, Error> {
        let root = root.as_ref().to_path_buf();
        let index_path = root.join(INDEX_FILE);
        let encrypted = fs::read(&index_path).map_err(|source| Error::ReadIndex {
            path: index_path,
            source,
        })?;
        let encoded = respack_crypto::decrypt(&config.keys.index, &config.crypto.magic, &encrypted)
            .map_err(Error::DecryptIndex)?;
        let index = bincode::deserialize(&encoded).map_err(Error::DeserializeIndex)?;

        Ok(Self {
            root,
            index,
            archive_key: config.keys.archive.clone(),
            magic: config.crypto.magic.clone(),
        })
    }

    /// 按逻辑路径读取资源。资源不存在时返回 `Ok(None)`。
    pub fn read(&self, path: impl AsRef<Path>) -> Result<Option<Vec<u8>>, Error> {
        let logical_path = normalize_logical_path(path.as_ref());
        let Some(entry) = self.index.files.get(&logical_path) else {
            return Ok(None);
        };

        let mut blocks = BTreeMap::new();
        let mut content = Vec::with_capacity(entry.size as usize);

        for part in &entry.parts {
            if !blocks.contains_key(&part.block) {
                let block_path = self.root.join(format!("respack-{:03}.bin", part.block));
                let encrypted = fs::read(&block_path).map_err(|source| Error::ReadBlock {
                    block: part.block,
                    path: block_path,
                    source,
                })?;
                let compressed =
                    respack_crypto::decrypt(&self.archive_key, &self.magic, &encrypted).map_err(
                        |source| Error::DecryptBlock {
                            block: part.block,
                            source,
                        },
                    )?;
                let decompressed = decompress_size_prepended(&compressed).map_err(|source| {
                    Error::DecompressBlock {
                        block: part.block,
                        message: source.to_string(),
                    }
                })?;
                blocks.insert(part.block, decompressed);
            }

            let block = blocks.get(&part.block).expect("数据块刚刚写入缓存");
            let start = usize::try_from(part.offset).map_err(|_| Error::InvalidPart {
                path: logical_path.clone(),
            })?;
            let length = usize::try_from(part.length).map_err(|_| Error::InvalidPart {
                path: logical_path.clone(),
            })?;
            let end = start
                .checked_add(length)
                .ok_or_else(|| Error::InvalidPart {
                    path: logical_path.clone(),
                })?;
            if end > block.len() {
                return Err(Error::InvalidPart {
                    path: logical_path.clone(),
                });
            }
            content.extend_from_slice(&block[start..end]);
        }

        if content.len() as u64 != entry.size {
            return Err(Error::InvalidPart { path: logical_path });
        }

        Ok(Some(content))
    }
}

/// 根据已经解析的配置生成资源归档。
pub fn pack(config: &Config) -> Result<PackReport, Error> {
    let chunk_size = usize::try_from(config.chunk_size).map_err(|_| Error::ChunkSizeTooLarge {
        size: config.chunk_size,
    })?;

    fs::create_dir_all(&config.archive).map_err(|source| Error::CreateDirectory {
        path: config.archive.clone(),
        source,
    })?;

    let files = collect_files(config)?;
    let mut index = Index::default();
    let mut block = Vec::with_capacity(chunk_size);
    let mut block_id = 0_u64;
    let mut report = PackReport::default();

    for file in files {
        if index.files.contains_key(&file.logical_path) {
            return Err(Error::DuplicatePath {
                path: file.logical_path,
            });
        }

        let content = fs::read(&file.source_path).map_err(|source| Error::Read {
            path: file.source_path.clone(),
            source,
        })?;
        let file_size = content.len() as u64;
        let mut entry = ResourceEntry {
            size: file_size,
            parts: Vec::new(),
        };

        report.files += 1;
        report.original_bytes += file_size;

        if content.is_empty() {
            index.files.insert(file.logical_path, entry);
            continue;
        }

        let mut start = 0;
        while start < content.len() {
            if block.len() == chunk_size {
                write_block(config, block_id, &block, &mut report)?;
                block.clear();
                block_id += 1;
            }

            let available = chunk_size - block.len();
            let length = available.min(content.len() - start);
            let offset = block.len() as u64;

            block.extend_from_slice(&content[start..start + length]);
            entry.parts.push(BlockPart {
                block: block_id,
                offset,
                length: length as u64,
            });
            start += length;
        }

        index.files.insert(file.logical_path, entry);
    }

    if !block.is_empty() {
        write_block(config, block_id, &block, &mut report)?;
    }

    write_index(config, &index)?;
    report.blocks = index
        .files
        .values()
        .flat_map(|entry| entry.parts.iter().map(|part| part.block))
        .max()
        .map_or(0, |last| last + 1);

    Ok(report)
}

fn collect_files(config: &Config) -> Result<Vec<SourceFile>, Error> {
    let mut files = Vec::new();

    for root in &config.inputs {
        for entry in WalkDir::new(root) {
            let entry = entry.map_err(|source| Error::Walk { source })?;
            if !entry.file_type().is_file() {
                continue;
            }

            let relative =
                entry
                    .path()
                    .strip_prefix(root)
                    .map_err(|_| Error::InvalidRelativePath {
                        path: entry.path().to_path_buf(),
                    })?;
            let logical_path = logical_path(root, relative);

            files.push(SourceFile {
                source_path: entry.path().to_path_buf(),
                logical_path,
            });
        }
    }

    files.sort_by(|left, right| left.logical_path.cmp(&right.logical_path));
    Ok(files)
}

fn logical_path(root: &Path, relative: &Path) -> String {
    let prefix = root.to_string_lossy().replace('\\', "/");
    let prefix = prefix.trim_end_matches('/');
    let relative = relative.to_string_lossy().replace('\\', "/");

    if relative.is_empty() {
        prefix.to_owned()
    } else {
        format!("{prefix}/{relative}")
    }
}

fn normalize_logical_path(path: &Path) -> String {
    let mut value = path.to_string_lossy().replace('\\', "/");
    while let Some(stripped) = value.strip_prefix("./") {
        value = stripped.to_owned();
    }
    value
}

fn write_block(
    config: &Config,
    block_id: u64,
    block: &[u8],
    report: &mut PackReport,
) -> Result<(), Error> {
    let compressed = compress_prepend_size(block);
    let encrypted = encrypt(&config.keys.archive, &config.crypto.magic, &compressed)
        .map_err(Error::EncryptBlock)?;
    let path = config.archive.join(format!("respack-{block_id:03}.bin"));

    fs::write(&path, &encrypted).map_err(|source| Error::Write { path, source })?;
    report.compressed_bytes += encrypted.len() as u64;
    Ok(())
}

fn write_index(config: &Config, index: &Index) -> Result<(), Error> {
    let encoded = bincode::serialize(index).map_err(Error::SerializeIndex)?;
    let encrypted =
        encrypt(&config.keys.index, &config.crypto.magic, &encoded).map_err(Error::EncryptIndex)?;
    let path = config.archive.join(INDEX_FILE);

    fs::write(&path, encrypted).map_err(|source| Error::Write { path, source })
}

#[derive(Debug)]
struct SourceFile {
    source_path: PathBuf,
    logical_path: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    files: BTreeMap<String, ResourceEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ResourceEntry {
    size: u64,
    parts: Vec<BlockPart>,
}

#[derive(Debug, Serialize, Deserialize)]
struct BlockPart {
    block: u64,
    offset: u64,
    length: u64,
}

/// 归档打包结果。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PackReport {
    /// 打包的文件数量。
    pub files: u64,
    /// 生成的数据块数量。
    pub blocks: u64,
    /// 输入文件的原始字节数。
    pub original_bytes: u64,
    /// 数据块加密后的总字节数，不包含索引文件。
    pub compressed_bytes: u64,
}

/// 归档生成过程中的错误。
#[derive(Debug, Error)]
pub enum Error {
    /// 配置读取或校验失败。
    #[error(transparent)]
    Config(#[from] respack_config::ConfigError),
    /// 配置中的切片大小无法转换为当前平台的 usize。
    #[error("切片大小 {size} 无法在当前平台表示")]
    ChunkSizeTooLarge { size: u64 },
    /// 无法创建归档目录。
    #[error("无法创建归档目录 {path}: {source}")]
    CreateDirectory { path: PathBuf, source: io::Error },
    /// 递归扫描目录失败。
    #[error("递归扫描目录失败: {source}")]
    Walk { source: walkdir::Error },
    /// 无法生成逻辑资源路径。
    #[error("无法生成资源逻辑路径: {path}")]
    InvalidRelativePath { path: PathBuf },
    /// 多个输入文件映射到了同一个逻辑路径。
    #[error("资源逻辑路径重复: {path}")]
    DuplicatePath { path: String },
    /// 无法读取输入文件。
    #[error("无法读取输入文件 {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    /// 无法写入归档文件。
    #[error("无法写入归档文件 {path}: {source}")]
    Write { path: PathBuf, source: io::Error },
    /// 数据块加密失败。
    #[error("数据块加密失败: {0}")]
    EncryptBlock(#[source] CryptoError),
    /// 索引加密失败。
    #[error("索引加密失败: {0}")]
    EncryptIndex(#[source] CryptoError),
    /// 索引序列化失败。
    #[error("索引序列化失败: {0}")]
    SerializeIndex(#[source] Box<bincode::ErrorKind>),
    /// 无法读取资源包索引。
    #[error("无法读取资源包索引: {path}: {source}")]
    ReadIndex { path: PathBuf, source: io::Error },
    /// 索引解密失败。
    #[error("资源包索引解密失败: {0}")]
    DecryptIndex(#[source] CryptoError),
    /// 索引反序列化失败。
    #[error("资源包索引反序列化失败: {0}")]
    DeserializeIndex(#[source] Box<bincode::ErrorKind>),
    /// 无法读取数据块。
    #[error("无法读取数据块 {block}: {path}: {source}")]
    ReadBlock {
        block: u64,
        path: PathBuf,
        source: io::Error,
    },
    /// 数据块解密失败。
    #[error("数据块 {block} 解密失败: {source}")]
    DecryptBlock { block: u64, source: CryptoError },
    /// 数据块解压失败。
    #[error("数据块 {block} 解压失败: {message}")]
    DecompressBlock { block: u64, message: String },
    /// 索引中的数据块范围不合法。
    #[error("资源 {path} 的数据块范围无效")]
    InvalidPart { path: String },
}
