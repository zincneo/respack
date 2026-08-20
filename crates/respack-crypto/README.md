# respack-crypto

`respack-crypto` 是 `respack` 内部使用的字节数据加解密 crate。

它只负责使用 XChaCha20-Poly1305 加密和解密数据，不处理文件路径、文件读写、RON 配置、LZ4 压缩或资源归档。

## 设计目标

- 只向 workspace 内部提供密钥类型和加解密能力；
- 自动生成并保存随机 nonce；
- 解密时验证密文是否被篡改；
- 隐藏算法、nonce、认证标签和密文格式细节；
- 让 `respack-config`、`respack` 和 `respack-archive` 不需要重复实现加解密流程。

## crate 内部 API

下面的 API 是 `respack-config`、`respack` 和 `respack-archive` 调用本 crate 时使用的内部能力，不属于最终应用的公共 API。

```rust
pub struct Key;
pub struct Magic;

impl Key {
    pub fn from_bytes(bytes: [u8; 32]) -> Self;
    pub fn from_hex(value: &str) -> Result<Self, Error>;
}

impl Magic {
    pub fn from_hex(value: &str) -> Result<Self, Error>;
}

pub fn encrypt(key: &Key, magic: &Magic, plaintext: &[u8]) -> Result<Vec<u8>, Error>;
pub fn decrypt(key: &Key, magic: &Magic, ciphertext: &[u8]) -> Result<Vec<u8>, Error>;
```

### `Key`

`Key` 表示一个 32 字节的加密密钥，由 `zeroize` 负责在生命周期结束时清理敏感数据。它只在 workspace 内部流转，不由根 `respack` 重新导出。

密钥可以由：

- `[u8; 32]` 构造；
- 配置文件中的 64 个十六进制字符构造。

`Key` 不实现 `Copy`。`Debug` 只输出脱敏标记；`Display` 输出完整的 64 个十六进制字符，适合配置工具明确展示或保存配置。

### `Magic`

`Magic` 是由配置文件提供的 8 字节格式标识，不在代码中写死。配置中使用 16 个十六进制字符表示。它会作为认证上下文传给加解密操作，用于避免不同用途的数据被错误地互换。

`Magic` 不是密钥，不承担保密职责，但必须固定为 8 字节。

### `encrypt`

传入 `Key`、`Magic` 和明文字节，返回包含随机 nonce、密文和认证标签的完整字节序列。

调用者不需要生成 nonce，也不需要自行拼接 nonce 或认证标签。

### `decrypt`

传入 `Key`、`Magic` 和 `encrypt` 返回的完整密文，验证 nonce、认证标签和数据完整性后返回明文。

密钥错误、密文被修改、密文格式错误或密文过短时，都返回明确的错误，不返回部分明文。

## 密文格式边界

密文格式由本 crate 内部管理，至少包含：

- 格式版本；
- XChaCha20 使用的 nonce；
- 加密后的数据和认证标签。

具体字节布局不作为稳定的应用层 API。未来格式升级时，通过版本字段支持兼容读取或明确拒绝旧格式。

本 crate 的基础 API 不额外暴露 `with_aad`；`Magic` 由配置后作为固定认证上下文传入。索引、归档数据块和本地加密文件使用不同的 `Key`，用途隔离由上层配置和调用流程保证。

## 错误

统一通过一个错误类型返回失败：

```rust
pub enum Error {
    InvalidKeyLength,
    InvalidKeyText,
    InvalidMagicLength,
    InvalidMagicText,
    InvalidCiphertext,
    EncryptionFailed,
    AuthenticationFailed,
    RandomnessUnavailable,
}
```

错误不包含密钥、明文或完整密文内容，避免敏感信息进入日志。

## 依赖

依赖由 workspace 根 `Cargo.toml` 统一管理：

- `chacha20poly1305`：XChaCha20-Poly1305 实现；
- `getrandom`：生成随机 nonce；
- `hex`：解析配置中的十六进制密钥；
- `zeroize`：清理密钥内存；
- `thiserror`：定义错误类型。

本 crate 不依赖 `ron`、`serde`、`std::fs` 或 `lz4_flex`。

## 使用边界

`respack-crypto` 的接口主要供根 `respack` 和 `respack-archive` 使用。最终应用只依赖根 `respack`，不直接调用本 crate 的底层加解密方法。

根 `respack` 的公共 API 不重新导出 `Key`、`encrypt`、`decrypt` 或底层错误类型。应用不需要持有或创建 `Key`，密钥由配置流程读取后在 workspace 内部传递。

上层职责如下：

```text
respack-config
    读取密钥字符串并校验配置

respack-config
    将配置中的密钥字符串转换为 Key
    将配置中的格式标识转换为 Magic

respack / respack-archive
    决定何时加密和解密

respack-crypto
    执行字节数据加解密
```

当前阶段只确定接口和边界，具体实现及测试将在后续步骤逐项添加。
