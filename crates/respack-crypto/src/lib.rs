//! `respack` 内部使用的字节数据加解密能力。
//!
//! 本 crate 不处理文件、路径、RON 配置或归档，只处理已经准备好的密钥、
//! 格式标识和字节数据。

use std::fmt::{self, Debug, Display, Formatter};

use chacha20poly1305::{
    Key as CipherKey, XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use thiserror::Error;
use zeroize::Zeroizing;

#[cfg(test)]
mod tests;

const KEY_SIZE: usize = 32;
/// 格式标识的固定长度，单位为字节。
pub const MAGIC_SIZE: usize = 8;
const NONCE_SIZE: usize = 24;
const TAG_SIZE: usize = 16;

/// 供不同资源用途使用的 32 字节加密密钥。
#[derive(Clone)]
pub struct Key {
    bytes: Zeroizing<[u8; KEY_SIZE]>,
}

impl Key {
    /// 从固定长度的字节数组创建密钥。
    pub fn from_bytes(bytes: [u8; KEY_SIZE]) -> Self {
        Self {
            bytes: Zeroizing::new(bytes),
        }
    }

    /// 从 64 个十六进制字符创建密钥。
    pub fn from_hex(value: &str) -> Result<Self, Error> {
        let decoded = hex::decode(value).map_err(Error::InvalidKeyText)?;
        let bytes: [u8; KEY_SIZE] =
            decoded
                .try_into()
                .map_err(|bytes: Vec<u8>| Error::InvalidKeyLength {
                    actual: bytes.len(),
                })?;

        Ok(Self::from_bytes(bytes))
    }
}

impl Debug for Key {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Key(REDACTED)")
    }
}

impl Display for Key {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&hex::encode(self.bytes.as_ref()))
    }
}

/// 加解密时使用的格式标识和认证上下文。
#[derive(Clone)]
pub struct Magic {
    bytes: Vec<u8>,
}

impl Magic {
    /// 从 16 个十六进制字符创建 8 字节格式标识。
    pub fn from_hex(value: &str) -> Result<Self, Error> {
        let bytes = hex::decode(value).map_err(Error::InvalidMagicText)?;
        if bytes.len() != MAGIC_SIZE {
            return Err(Error::InvalidMagicLength {
                actual: bytes.len(),
            });
        }

        Ok(Self { bytes })
    }
}

impl Debug for Magic {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("Magic")
            .field(&hex::encode(&self.bytes))
            .finish()
    }
}

impl Display for Magic {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&hex::encode(&self.bytes))
    }
}

/// 使用指定密钥和格式标识加密字节数据。
pub fn encrypt(key: &Key, magic: &Magic, plaintext: &[u8]) -> Result<Vec<u8>, Error> {
    let mut nonce = [0_u8; NONCE_SIZE];
    getrandom::fill(&mut nonce).map_err(Error::RandomnessUnavailable)?;

    let cipher = cipher_for(key);
    let encrypted = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad: &magic.bytes,
            },
        )
        .map_err(|_| Error::EncryptionFailed)?;

    let mut output = Vec::with_capacity(NONCE_SIZE + encrypted.len());
    output.extend_from_slice(&nonce);
    output.extend_from_slice(&encrypted);
    Ok(output)
}

/// 使用指定密钥和格式标识解密字节数据。
pub fn decrypt(key: &Key, magic: &Magic, ciphertext: &[u8]) -> Result<Vec<u8>, Error> {
    if ciphertext.len() < NONCE_SIZE + TAG_SIZE {
        return Err(Error::InvalidCiphertext);
    }

    let (nonce, encrypted) = ciphertext.split_at(NONCE_SIZE);
    cipher_for(key)
        .decrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: encrypted,
                aad: &magic.bytes,
            },
        )
        .map_err(|_| Error::AuthenticationFailed)
}

fn cipher_for(key: &Key) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new(CipherKey::from_slice(key.bytes.as_ref()))
}

/// 加解密过程中可能发生的错误。
#[derive(Debug, Error)]
pub enum Error {
    /// 密钥不是 32 字节。
    #[error("密钥必须是 32 字节，实际为 {actual} 字节")]
    InvalidKeyLength { actual: usize },
    /// 密钥不是合法的十六进制文本。
    #[error("密钥不是合法的十六进制文本: {0}")]
    InvalidKeyText(#[source] hex::FromHexError),
    /// 格式标识不是 8 字节。
    #[error("格式标识必须是 {MAGIC_SIZE} 字节，实际为 {actual} 字节")]
    InvalidMagicLength { actual: usize },
    /// 格式标识不是合法的十六进制文本。
    #[error("格式标识不是合法的十六进制文本: {0}")]
    InvalidMagicText(#[source] hex::FromHexError),
    /// 密文长度不足以包含 nonce 和认证标签。
    #[error("密文长度不足")]
    InvalidCiphertext,
    /// 加密操作失败。
    #[error("加密操作失败")]
    EncryptionFailed,
    /// 密文认证失败，可能是密钥、格式标识错误或数据已被修改。
    #[error("密文认证失败")]
    AuthenticationFailed,
    /// 系统无法提供安全随机数。
    #[error("无法生成安全随机数: {0}")]
    RandomnessUnavailable(getrandom::Error),
}
