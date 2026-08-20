# respack-archive

`respack-archive` 负责根据 `respack-config` 生成分块资源包。

## 对外接口

```rust
pub fn pack_from_config(
    path: impl AsRef<std::path::Path>,
) -> Result<PackReport, Error>;

pub fn pack(config: &respack_config::Config) -> Result<PackReport, Error>;
```

其它项目只需要准备 RON 配置文件，然后调用：

```rust
let report = respack_archive::pack_from_config("respack.ron")?;
println!("生成了 {} 个数据块", report.blocks);
```

## 打包规则

`chunk_size` 表示所有输入文件共同填充时，一个数据块允许的最大原始大小，不是单个文件的大小。

例如多个文件依次填充：

```text
a.png + b.png + c.dat
        ↓ 总大小未超过 chunk_size
respack-000.bin
```

当当前数据块达到 `chunk_size` 后，后续内容进入下一个数据块。单个大文件也可以跨越多个数据块。

每个数据块的处理流程：

```text
原始文件内容拼接
    -> LZ4 压缩
    -> 使用 archive Key 加密
    -> respack-xxx.bin
```

索引记录每个逻辑资源的大小，以及它在一个或多个数据块中的编号、偏移和长度。索引本身序列化后使用 `index Key` 加密为 `respack.index`。

归档目录结构：

```text
resource-pack/
├── respack.index
├── respack-000.bin
├── respack-001.bin
└── ...
```

当前版本同时提供归档打包接口和按逻辑路径读取资源的内部接口；根 `respack` crate 会将读取能力封装到 `ResourceStore` 中。
