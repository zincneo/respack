# respack-bevy-demo

独立的 Bevy 项目，演示使用 respack 读取归档资源，并在 bsn! 中直接使用资源路径。

它不属于 respack workspace，根目录拥有自己的 Cargo.toml 和 flake.nix。

## 目录

~~~text
bevy-demo/
├── Cargo.toml
├── flake.nix
├── build.rs
├── respack-config.ron
├── assets/test_pack/a.png
├── data/test_pack/resource.json
└── src/main.rs
~~~

图片和文本资源复制自 respack-archive 示例目录。

## 核心代码

配置在编译期内嵌：

~~~rust
const CONFIG: &str = include_str!("../respack-config.ron");
~~~

插件注册 respack 资源读取器：

~~~rust
RespackPlugin::from_ron(CONFIG, "resource-pack")?
~~~

场景中按 Bevy 默认约定使用相对于 assets 根目录的路径：

~~~rust
commands.spawn(bsn! {
    Sprite {
        image: "test_pack/a.png",
    }
});
~~~

bsn! 会在解析 Handle<Image> 字段时通过 Bevy AssetServer 加载该路径，插件内部会将其映射到归档中的
assets/test_pack/a.png。普通字节资源仍然使用完整路径，例如 data/test_pack/resource.json。

## 构建行为

- Debug：直接读取 assets/test_pack/a.png；
- Release：build.rs 调用 respack_archive::pack_from_config 生成 resource-pack/，
  再从归档中读取相同路径；
- respack-config.ron 通过 include_str! 编译进可执行文件；
- resource-pack/ 需要和 Release 可执行文件一起部署。

## 桌面环境运行

当前环境不执行 Bevy 构建。进入具备图形环境的机器后，在本目录运行：

~~~bash
nix develop
cargo run
cargo run --release
~~~

flake.nix 复制自 application 项目，提供 Bevy 桌面构建和运行所需的系统依赖。
