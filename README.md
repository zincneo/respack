# respack

面向 Rust GUI、CLI 和其它应用的资源文件读写与归档工具。

应用只使用路径和字节数据，库内部处理配置、压缩、加密、索引以及 Debug/Release 差异。

## 架构

```text
respack                 # 应用使用的 facade
├── respack-config      # RON 配置解析和校验
├── respack-crypto      # XChaCha20-Poly1305 字节加解密
└── respack-archive     # 分块、LZ4、索引和归档读写
```

依赖方向：`respack → config → crypto`，`respack → archive → config/crypto`。

workspace 根 `Cargo.toml` 的 `[workspace.dependencies]` 统一管理所有依赖版本。

## 根 crate API

应用通常只依赖 `respack`：

```rust
use respack::ResourceStore;

let store = ResourceStore::open("config.ron", "resource-pack")?;
let data = store.read("assets/images/a.png")?;
store.write("user/cache.bin", &data)?;

// 也可以将 RON 编译进可执行文件：
const CONFIG: &str = include_str!("../respack-config.ron");
let store = ResourceStore::from_ron(CONFIG, "resource-pack")?;
```

构建阶段生成资源包：

```rust
let report = respack::pack_from_config("config.ron")?;
println!("{} 个文件，{} 个数据块", report.files, report.blocks);
```

主要接口：

- `ResourceStore::open(config, archive_root)`：读取配置并创建资源访问器；
- `ResourceStore::from_ron(ron, archive_root)`：从 RON 字符串创建资源访问器；
- `ResourceStore::read(path) -> Result<Vec<u8>, Error>`：读取资源；
- `ResourceStore::write(path, data) -> Result<(), Error>`：写入资源；
- `pack_from_config(path) -> Result<PackReport, Error>`：按配置生成资源包。

启用 `bevy` feature 后，还提供 `RespackPlugin` 和 Bevy 资源 `RespackStore`：

```toml
respack = { version = "0.1", features = ["bevy"] }
```

```rust
use respack::RespackPlugin;

const CONFIG: &str = include_str!("../respack-config.ron");

App::new()
    .add_plugins((
        RespackPlugin::from_ron(CONFIG, "resource-pack")?,
        DefaultPlugins.set(AssetPlugin {
            file_path: ".".into(),
            ..default()
        }),
    ));
```

Bevy 适配固定使用 Bevy `0.19.0`，并关闭其默认 features；默认使用 `respack` 时不会引入 Bevy。
Bevy `AssetServer` 使用相对于默认 `assets` 根目录的路径，例如 `images/a.png`；插件内部映射到
归档中的 `assets/images/a.png`。`RespackStore` 则使用完整路径，例如 `data/locales/zh-CN.json`，
并作为 Bevy Resource 插入 World。

## 配置

```ron
(
    archive: "resource-pack",
    chunk_size: 41943040, // 40 MiB，单位：字节
    keys: (
        file: "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff",
        index: "1111222233334444555566667777888811112222333344445555666677778888",
        archive: "2222333344445555666677778888999922223333444455556666777788889999",
    ),
    crypto: (magic: "72737061636b7631"),
    inputs: ["assets", "data"],
)
```

- `archive`：打包输出目录；
- `chunk_size`：每个块的原始容量，范围为 10 MiB–2 GiB；
- `keys.file`：Release 下本地 `.enc` 文件的密钥；
- `keys.index`：`respack.index` 的密钥；
- `keys.archive`：`respack-xxx.bin` 的密钥；
- `crypto.magic`：8 字节格式标识和认证上下文；
- `inputs`：输入目录，同时作为资源逻辑路径前缀。

密钥为 64 个十六进制字符（32 字节），`magic` 为 16 个十六进制字符（8 字节）。
模板：`crates/respack-config/config-template.ron`。

## 运行时行为

相对路径相对于进程当前工作目录，绝对路径直接使用。

| 构建模式 | `read(path)` | `write(path, data)` |
| --- | --- | --- |
| Debug | 直接读取 `path` | 直接写入 `path` |
| Release | 先查 `archive_root` 中的归档；找不到则读取 `path.enc` | 压缩、加密后写入 `path.enc` |

归档目录结构：

```text
resource-pack/
├── respack.index
├── respack-000.bin
└── respack-001.bin
```

索引记录资源所在块、偏移和长度；读取资源只处理相关数据块，不解包整个资源包。

## 依赖用途

- `ron`、`serde`：配置和索引序列化；
- `chacha20poly1305`：XChaCha20-Poly1305；
- `getrandom`、`hex`、`zeroize`：随机 nonce、十六进制解析、密钥清理；
- `lz4_flex`：压缩和解压；
- `bincode`：索引编码；
- `walkdir`：递归遍历输入目录；
- `thiserror`：错误类型；
- `owo-colors`：示例输出。

## 命令

```bash
just config-example   # 配置示例
just crypto-example   # 加解密示例
just archive-example  # 归档示例
just test             # workspace 测试
just verify           # fmt、check、test
```
