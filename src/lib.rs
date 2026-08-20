//! 面向应用层的资源文件统一读写 facade。
//!
//! 应用只需要提供配置和资源包根目录，然后通过逻辑路径读写字节数据。
//! Debug 和 Release 的文件处理细节由本 crate 内部决定。

#[cfg(feature = "bevy")]
mod bevy;

#[cfg(feature = "bevy")]
pub use bevy::{RespackPlugin, RespackStore};

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use lz4_flex::{compress_prepend_size, decompress_size_prepended};
use respack_archive::Archive;
use respack_config::Config;
use respack_crypto::{Error as CryptoError, decrypt, encrypt};
use thiserror::Error;

/// 归档打包结果类型。
pub use respack_archive::PackReport;

const ENCRYPTED_SUFFIX: &str = ".enc";

/// 资源文件统一读写入口。
pub struct ResourceStore {
    config: Config,
    archive: Option<Archive>,
}

impl ResourceStore {
    /// 读取配置并创建资源 Store。
    ///
    /// `archive_root` 是 Release 运行时资源包目录，目录中应包含
    /// `respack.index` 和 `respack-xxx.bin` 文件。
    pub fn open(config: impl AsRef<Path>, archive_root: impl AsRef<Path>) -> Result<Self, Error> {
        let config = Config::load(config)?;
        Self::from_config(config, archive_root)
    }

    /// 从 RON 配置字符串创建资源 Store。
    ///
    /// 适合配合 `include_str!` 使用，将配置编译进应用程序，运行时不再依赖
    /// 外部的 RON 文件。`archive_root` 仍然是 Release 下资源包所在的目录。
    pub fn from_ron(ron: &str, archive_root: impl AsRef<Path>) -> Result<Self, Error> {
        let config = Config::from_ron(ron)?;
        Self::from_config(config, archive_root)
    }

    fn from_config(config: Config, archive_root: impl AsRef<Path>) -> Result<Self, Error> {
        let archive_root = archive_root.as_ref();

        let archive = if cfg!(debug_assertions) {
            None
        } else {
            let index_path = archive_root.join("respack.index");
            if index_path.exists() {
                Some(Archive::open(archive_root, &config)?)
            } else {
                None
            }
        };

        Ok(Self { config, archive })
    }

    /// 按传入路径读取资源内容。
    ///
    /// Debug 下直接读取路径本身；Release 下先从资源包查找，找不到时
    /// 回退到路径追加 `.enc` 后的本地加密文件。
    pub fn read(&self, path: impl AsRef<Path>) -> Result<Vec<u8>, Error> {
        let path = path.as_ref();

        if cfg!(debug_assertions) {
            return fs::read(path).map_err(|source| Error::Read {
                path: path.to_path_buf(),
                source,
            });
        }

        if let Some(archive) = &self.archive {
            if let Some(content) = archive.read(path)? {
                return Ok(content);
            }
        }

        let encrypted_path = encrypted_path(path);
        let encrypted = fs::read(&encrypted_path).map_err(|source| Error::Read {
            path: encrypted_path.clone(),
            source,
        })?;
        let compressed = decrypt(
            &self.config.keys.file,
            &self.config.crypto.magic,
            &encrypted,
        )
        .map_err(Error::DecryptFile)?;

        decompress_size_prepended(&compressed).map_err(|source| Error::DecompressFile {
            path: encrypted_path,
            message: source.to_string(),
        })
    }

    /// 将字节内容写入资源路径。
    ///
    /// Debug 下直接写入路径本身；Release 下写入路径追加 `.enc` 后的
    /// 本地加密文件，不修改已经生成的资源包。
    pub fn write(&self, path: impl AsRef<Path>, content: &[u8]) -> Result<(), Error> {
        let path = path.as_ref();

        if cfg!(debug_assertions) {
            write_file(path, content)
        } else {
            let encrypted_path = encrypted_path(path);
            let compressed = compress_prepend_size(content);
            let encrypted = encrypt(
                &self.config.keys.file,
                &self.config.crypto.magic,
                &compressed,
            )
            .map_err(Error::EncryptFile)?;
            write_file(&encrypted_path, &encrypted)
        }
    }
}

/// 使用配置文件生成资源归档。
pub fn pack_from_config(config: impl AsRef<Path>) -> Result<PackReport, Error> {
    Ok(respack_archive::pack_from_config(config)?)
}

fn encrypted_path(path: &Path) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(ENCRYPTED_SUFFIX);
    PathBuf::from(value)
}

fn write_file(path: &Path, content: &[u8]) -> Result<(), Error> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(|source| Error::CreateDirectory {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    fs::write(path, content).map_err(|source| Error::Write {
        path: path.to_path_buf(),
        source,
    })
}

/// 根 facade 可能返回的错误。
#[derive(Debug, Error)]
pub enum Error {
    /// 配置读取或校验失败。
    #[error(transparent)]
    Config(#[from] respack_config::ConfigError),
    /// 归档读取失败。
    #[error(transparent)]
    Archive(#[from] respack_archive::Error),
    /// 无法读取本地文件。
    #[error("无法读取文件 {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    /// 无法创建父目录。
    #[error("无法创建目录 {path}: {source}")]
    CreateDirectory { path: PathBuf, source: io::Error },
    /// 无法写入本地文件。
    #[error("无法写入文件 {path}: {source}")]
    Write { path: PathBuf, source: io::Error },
    /// 本地文件解密失败。
    #[error("本地文件解密失败: {0}")]
    DecryptFile(#[source] CryptoError),
    /// 本地文件加密失败。
    #[error("本地文件加密失败: {0}")]
    EncryptFile(#[source] CryptoError),
    /// 本地文件解压失败。
    #[error("本地文件 {path} 解压失败: {message}")]
    DecompressFile { path: PathBuf, message: String },
}
