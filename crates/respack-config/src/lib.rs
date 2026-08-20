//! `respack` 共用的 RON 配置类型、读取和校验功能。
//!
//! 该 crate 只负责描述和校验配置，不执行文件加解密、压缩或归档读写。

use std::{
    fmt::{self, Display, Formatter},
    fs,
    path::{Path, PathBuf},
};

use respack_crypto::{Key, Magic};
use serde::Deserialize;
use thiserror::Error;

#[cfg(test)]
mod tests;

/// 允许的最小数据块大小：10 MiB。
pub const MIN_CHUNK_SIZE: u64 = 10 * 1024 * 1024;

/// 允许的最大数据块大小：2 GiB。
pub const MAX_CHUNK_SIZE: u64 = 2 * 1024 * 1024 * 1024;

/// 资源打包和运行时读取共用的配置。
#[derive(Debug)]
pub struct Config {
    /// 打包时生成资源包的输出目录。
    pub archive: PathBuf,
    /// 每个归档数据块的原始大小，单位为字节。
    pub chunk_size: u64,
    /// 三类资源数据使用的密钥配置。
    pub keys: Keys,
    /// 加解密使用的格式标识。
    pub crypto: CryptoConfig,
    /// 需要被打包的输入目录。
    ///
    /// 输入目录的路径同时作为资源在归档中的逻辑路径前缀。
    pub inputs: Vec<PathBuf>,
}

impl Config {
    /// 从指定路径读取并解析 RON 配置，同时执行基础字段校验。
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let path = path.as_ref();
        let content = fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.to_path_buf(),
            source,
        })?;

        Self::from_ron(&content)
    }

    /// 解析 RON 配置，同时执行基础字段校验。
    pub fn from_ron(content: &str) -> Result<Self, ConfigError> {
        let raw: RawConfig = ron::from_str(content).map_err(ConfigError::Parse)?;
        let config = Self::try_from(raw)?;
        config.validate()?;
        Ok(config)
    }

    /// 校验配置中当前阶段能够确定的约束。
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.archive.as_os_str().is_empty() {
            return Err(ConfigError::EmptyArchivePath);
        }

        if !(MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&self.chunk_size) {
            return Err(ConfigError::InvalidChunkSize);
        }

        if self.inputs.is_empty() {
            return Err(ConfigError::NoInputs);
        }

        for (index, input) in self.inputs.iter().enumerate() {
            if input.as_os_str().is_empty() {
                return Err(ConfigError::EmptyInputPath { index });
            }
        }

        Ok(())
    }
}

impl TryFrom<RawConfig> for Config {
    type Error = ConfigError;

    fn try_from(raw: RawConfig) -> Result<Self, Self::Error> {
        Ok(Self {
            archive: raw.archive,
            chunk_size: raw.chunk_size,
            keys: Keys::try_from(raw.keys)?,
            crypto: CryptoConfig {
                magic: Magic::from_hex(&raw.crypto.magic)
                    .map_err(|source| ConfigError::InvalidMagic { source })?,
            },
            inputs: raw.inputs,
        })
    }
}

impl Display for Config {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "资源打包配置")?;
        writeln!(formatter, "  归档目录: {}", self.archive.display())?;
        writeln!(formatter, "  切片大小: {} 字节", self.chunk_size)?;
        writeln!(formatter, "  密钥配置:")?;
        writeln!(formatter, "    本地文件: {}", self.keys.file)?;
        writeln!(formatter, "    索引文件: {}", self.keys.index)?;
        writeln!(formatter, "    归档数据: {}", self.keys.archive)?;
        writeln!(formatter, "  格式标识: {}", self.crypto.magic)?;
        writeln!(formatter, "  输入目录:")?;

        for (index, input) in self.inputs.iter().enumerate() {
            writeln!(formatter, "    {}. {}", index + 1, input.display())?;
        }

        Ok(())
    }
}

/// 三类资源数据使用的内部密钥。
#[derive(Debug)]
pub struct Keys {
    /// Release 下归档外的本地 `.enc` 文件使用的密钥。
    pub file: Key,
    /// `respack.index` 使用的密钥。
    pub index: Key,
    /// `respack-xxx.bin` 数据块使用的密钥。
    pub archive: Key,
}

impl TryFrom<RawKeys> for Keys {
    type Error = ConfigError;

    fn try_from(raw: RawKeys) -> Result<Self, Self::Error> {
        Ok(Self {
            file: parse_key("file", &raw.file)?,
            index: parse_key("index", &raw.index)?,
            archive: parse_key("archive", &raw.archive)?,
        })
    }
}

/// 加解密相关的配置。
#[derive(Debug)]
pub struct CryptoConfig {
    /// 由配置提供的格式标识和认证上下文。
    pub magic: Magic,
}

#[derive(Debug, Deserialize)]
struct RawConfig {
    archive: PathBuf,
    chunk_size: u64,
    keys: RawKeys,
    crypto: RawCryptoConfig,
    inputs: Vec<PathBuf>,
}

#[derive(Debug, Deserialize)]
struct RawKeys {
    file: String,
    index: String,
    archive: String,
}

#[derive(Debug, Deserialize)]
struct RawCryptoConfig {
    magic: String,
}

fn parse_key(name: &'static str, value: &str) -> Result<Key, ConfigError> {
    Key::from_hex(value).map_err(|source| ConfigError::InvalidKey { name, source })
}

/// 配置读取、解析或校验失败。
#[derive(Debug, Error)]
pub enum ConfigError {
    /// 无法读取配置文件。
    #[error("无法读取配置文件 {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// RON 内容格式错误。
    #[error("RON 配置解析失败: {0}")]
    Parse(ron::error::SpannedError),
    /// 归档输出目录不能为空。
    #[error("归档目录不能为空")]
    EmptyArchivePath,
    /// 数据块大小不在 10 MiB 到 2 GiB 的允许范围内。
    #[error("切片大小必须在 10 MiB 到 2 GiB 之间")]
    InvalidChunkSize,
    /// 至少需要一个打包输入目录。
    #[error("至少需要配置一个输入目录")]
    NoInputs,
    /// 密钥格式或长度不合法。
    #[error("{name} 密钥无效: {source}")]
    InvalidKey {
        name: &'static str,
        #[source]
        source: respack_crypto::Error,
    },
    /// 格式标识格式或长度不合法。
    #[error("加解密格式标识无效: {source}")]
    InvalidMagic {
        #[source]
        source: respack_crypto::Error,
    },
    /// 输入目录路径不能为空。
    #[error("第 {index} 个输入目录路径不能为空")]
    EmptyInputPath { index: usize },
}
