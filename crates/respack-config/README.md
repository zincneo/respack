# respack-config

读取并校验 `respack` 的 RON 配置。不负责文件读写、压缩、加密或归档。

## 配置格式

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

字段：`archive` 为输出目录；`chunk_size` 为块原始容量，范围 10 MiB–2 GiB；
三个 `keys` 值各为 64 个十六进制字符（32 字节）；`magic` 为 16 个十六进制字符（8 字节）；
`inputs` 为输入目录，也决定资源逻辑路径前缀。

完整模板见 `config-template.ron`。

## API

```rust
use respack_config::Config;

let config = Config::load("config.ron")?;
println!("{}", config);

let text = std::fs::read_to_string("config.ron")?;
let config = Config::from_ron(&text)?;
config.validate()?;
```

- `Config::load(path)`：读取并解析 RON 文件；
- `Config::from_ron(text)`：解析 RON 文本；
- `Config::validate()`：执行字段校验；
- `Config`、`Keys`、`CryptoConfig`：提供已解析配置；
- `ConfigError`：配置错误；
- `MIN_CHUNK_SIZE`、`MAX_CHUNK_SIZE`：块大小边界。

密钥和 `magic` 会在解析时转换为 `respack-crypto` 的 `Key` 和 `Magic`。

## 依赖和示例

- `ron`、`serde`：配置反序列化；
- `respack-crypto`：创建并校验密钥和格式标识；
- `thiserror`：错误类型。

```bash
just config-example
```
