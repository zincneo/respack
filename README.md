# respack

`respack` 是一个面向 Rust GUI、CLI 和其它应用的资源文件读写与打包工具。

应用只需要按路径读写 `Vec<u8>`，以及在构建时提供路径数组生成资源包，不需要处理文件加密、LZ4 压缩、归档索引和 Debug/Release 差异。

## 编译配置

workspace 已统一配置编译模式：

- Debug：关闭优化，保留完整调试信息、断言和溢出检查，启用增量编译；
- Release：启用最高优化、Fat LTO 和单 codegen unit，移除符号并使用 `abort` panic，以减小产物并提升运行效率。

## 项目架构

项目由 4 个 crate 组成：

```text
respack/                    # facade，对外提供统一 API
├── crates/respack-config/  # RON 配置解析和校验
├── crates/respack-crypto/  # XChaCha20-Poly1305 加解密
└── crates/respack-archive/ # 分块、LZ4、索引和归档读写
```

依赖方向：

```text
应用或 xtask
      ↓
   respack
   ├── respack-config ── respack-crypto
   ├── respack-archive ── respack-crypto
   └── respack-crypto
```

所有跨 crate 共用的依赖统一在 workspace 根 `Cargo.toml` 的
`[workspace.dependencies]` 中声明，子 crate 使用 `workspace = true` 引用，保证整个项目使用同一份版本配置。

### `respack`

根 facade crate，应用和 `xtask` 只依赖它。

负责组合配置、文件后端、归档后端和加解密能力，并根据编译模式选择读取策略。初始化时由应用传入资源包根目录；加密、压缩和索引的具体类型不向应用层暴露。

### `respack-config`

负责读取和校验 RON 配置文件，提供运行时和打包流程共用的配置对象。

它只描述“应该如何处理”，不执行文件读写或压缩，包括：归档输出目录、输入目录、切片大小和三类密钥配置。配置 crate 将三类密钥解析为 `respack-crypto` 的内部密钥类型，输入目录路径同时作为资源包中的逻辑路径前缀。

依赖：`ron`、`serde`、`respack-crypto`、`thiserror`。

### `respack-crypto`

只负责字节数据的加解密，不处理路径、目录、配置和归档。

使用 XChaCha20-Poly1305，提供内部使用的 `Key`、加密和解密能力。索引、归档数据块和本地加密文件由上层分别传入不同用途的密钥。

依赖：`chacha20poly1305`、`getrandom`、`zeroize`、`thiserror`。

### `respack-archive`

负责从输入路径生成归档，并根据索引读取单个资源。

它负责递归扫描、切片、LZ4 压缩、索引生成和数据块读写，但不决定 Debug/Release 行为，也不解析 RON 配置。

归档文件由一个独立加密的索引和多个独立数据块组成：

```text
resource-pack/
├── respack.index       # 使用 index 密钥加密
├── respack-000.bin     # 使用 archive 密钥加密
├── respack-001.bin
└── ...
```

每个数据块独立压缩和加密，索引记录逻辑路径、数据块编号、偏移、长度和解压后的大小，因此读取单个资源不需要解包全部资源。

依赖：`walkdir`、`lz4_flex`、`bincode`、`serde`、`respack-config`、`respack-crypto`、`thiserror`。

## 配置文件

运行时和 `xtask` 使用同一个 RON 配置文件：

```ron
(
    archive: "resource-pack",
    chunk_size: 41943040,
    keys: (
        file: "...64 个十六进制字符...",
        index: "...64 个十六进制字符...",
        archive: "...64 个十六进制字符...",
    ),
    crypto: (
        magic: "...16 个十六进制字符...",
    ),
    inputs: [
        "assets",
        "data",
    ],
)
```

密钥用途固定为：

- `file`：Release 下归档外的本地 `.enc` 文件；
- `index`：`respack.index`；
- `archive`：所有 `respack-xxx.bin` 数据块。
- `crypto.magic`：加解密格式标识和认证上下文。

三个密钥都必须是 64 个十六进制字符，即 32 字节。`crypto.magic` 必须是 16 个十六进制字符，即 8 字节。它们使用字符串表示，以保留前导零并明确限制字符数量；普通数字无法可靠表示完整的 32 字节密钥。

配置 crate 负责格式解析、密钥转换和切片大小校验。`chunk_size` 必须在 10 MiB 到 2 GiB（含边界）之间；真正的密钥对象和加密操作由 `respack-crypto` 负责。

## 运行时行为

传给 `ResourceStore` 的路径按以下规则解释：

- 相对路径：相对于程序当前工作目录；
- 绝对路径：直接使用，不再拼接其它根路径。

### Debug

Debug 下只按传入路径直接读取和写入普通文件，不访问资源包，也不自动增加 `.enc` 后缀。

例如：

```text
read("assets/images/a.png")
    -> 当前工作目录/assets/images/a.png
```

### Release

`ResourceStore` 初始化时由外部传入资源包根目录：

```text
pack-root/
├── respack.index
├── respack-000.bin
└── respack-001.bin
```

读取时：

- 先在资源包根目录的 `respack.index` 中查找传入路径；
- 找到后根据索引读取对应数据块，解密并解压后返回；
- 找不到时回退到传入路径追加 `.enc` 后的本地文件；
- 如果传入的是绝对路径，`.enc` 直接追加在绝对路径之后。

例如：

```text
read("assets/images/a.png")
    -> 资源包根目录/respack.index
    -> 资源包根目录/respack-xxx.bin
    -> 找不到时回退到当前工作目录/assets/images/a.png.enc
```

写入时：

- Debug：直接写入传入路径；
- Release：写入传入路径追加 `.enc` 后的本地文件，不修改资源包；
- 归档数据块：先 LZ4 压缩，再使用 `archive` 密钥加密；
- 本地加密文件：使用 `file` 密钥处理。

`archive` 是打包时的资源包输出目录，运行时使用的资源包根目录由外部传入，不要求和打包时的本地输出路径相同。

## 根 crate 对外 API

应用层只需要以下接口：

```rust
pub struct ResourceStore;

impl ResourceStore {
    pub fn open(
        config: impl AsRef<std::path::Path>,
        archive_root: impl AsRef<std::path::Path>,
    ) -> Result<Self, Error>;
    pub fn read(&self, path: impl AsRef<std::path::Path>) -> Result<Vec<u8>, Error>;
    pub fn write(&self, path: impl AsRef<std::path::Path>, data: &[u8]) -> Result<(), Error>;
}

pub fn pack_from_config(
    config: impl AsRef<std::path::Path>,
) -> Result<PackReport, Error>;
```

`ResourceStore` 隐藏所有后端差异；`pack_from_config` 供项目的 `xtask` 或构建流程调用。

## 实现顺序

1. `respack-config`：配置结构、RON 解析和校验；
2. `respack-crypto`：密钥和基础加解密；
3. `respack-archive`：索引、切片、压缩和归档读写；
4. `respack`：Debug/Release 后端和统一 API；
5. 按阶段补充测试及 `xtask`/构建集成。
