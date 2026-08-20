# respack-archive

把多个输入目录打包为可按逻辑路径读取的分块资源包。

## 格式和流程

```text
输入文件 → 按原始总大小填充块 → LZ4 压缩 → 加密

resource-pack/
├── respack.index       # index Key 加密
├── respack-000.bin    # archive Key 加密
└── respack-001.bin
```

多个小文件可以共享一个块，大文件可以跨块。索引保存逻辑路径、原始大小、块编号、
偏移和长度。读取单个资源时只读取相关块，再解压块并提取对应范围。

输入目录同时是逻辑路径前缀，例如 `assets/images/a.png` 读取时仍使用该路径。

## API

```rust
use respack_archive::{pack_from_config, Archive};
use respack_config::Config;

let report = pack_from_config("config.ron")?;
println!("{} 个文件，{} 个数据块", report.files, report.blocks);

let config = Config::load("config.ron")?;
let archive = Archive::open("resource-pack", &config)?;
let data = archive.read("assets/images/a.png")?;
```

- `pack_from_config(path)`：读取 RON 并生成资源包；
- `pack(&Config)`：使用已解析配置生成资源包；
- `Archive::open(root, &Config)`：加载并解密索引；
- `Archive::read(path)`：读取资源，不存在时返回 `Ok(None)`；
- `PackReport`：文件数、块数、原始大小和块文件大小；
- `Error`：配置、文件、索引、解密、解压和范围错误。

配置模板见 `respack-config/config-template.ron`。示例使用本 crate 根目录的配置和测试目录：

```bash
just archive-example
```

## 依赖

- `respack-config`：读取和校验配置；
- `respack-crypto`：加密索引和数据块；
- `lz4_flex`：块压缩和解压；
- `bincode`、`serde`：索引序列化；
- `walkdir`：递归收集文件；
- `thiserror`：错误类型。
