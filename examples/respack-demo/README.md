# respack-demo

独立的 Cargo 项目，演示其它 Rust 项目如何使用 respack。

## 结构

~~~text
respack-demo/
├── Cargo.toml
├── build.rs                 # Release 构建时直接调用 respack-archive
├── src/main.rs              # 应用入口
├── respack-config.ron       # 编译时读取，运行时不依赖
└── data/test_pack/          # 待打包资源
~~~

资源文件复制自 crates/respack-archive/data/test_pack。

## 构建流程

~~~text
cargo build --release
        ↓
build.rs 调用 respack_archive::pack_from_config
        ↓
生成 resource-pack/
        ↓
include_str! 将 respack-config.ron 编译进可执行文件
        ↓
main.rs 使用 ResourceStore::from_ron 读取资源
~~~

Debug 构建直接读取原始文件，不生成资源包；Release 构建从资源包读取。
两种模式下应用都只使用相同的逻辑路径。

## 运行

在本目录执行：

~~~bash
cargo run
cargo run --release
~~~

src/main.rs 使用：

~~~rust
const CONFIG: &str = include_str!("../respack-config.ron");
let store = respack::ResourceStore::from_ron(CONFIG, "resource-pack")?;
let content = store.read("data/test_pack/resource.json")?;
println!("{}", String::from_utf8(content)?);
~~~

运行时不需要部署 respack-config.ron；Release 构建生成的 resource-pack 仍需与应用一起部署。

## 配置

respack-config.ron 的 inputs 为 data，因此资源逻辑路径为：

~~~text
data/test_pack/resource.json
~~~

示例密钥仅用于演示，真实项目必须替换并妥善管理。chunk_size 单位为字节，允许范围为 10 MiB 到 2 GiB。
