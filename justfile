# 显示所有常用任务。
default:
    @just --list

# 检查整个 workspace 是否能够编译。
check:
    cargo check --workspace

# 运行整个 workspace 的测试。
test:
    cargo test --workspace

# 只运行 respack-config 子 crate 的测试。
test-config:
    cargo test -p respack-config

# 只运行 respack-crypto 子 crate 的测试。
test-crypto:
    cargo test -p respack-crypto

# 只运行 respack-archive 子 crate 的测试。
test-archive:
    cargo test -p respack-archive

# 读取并打印 respack-config 的示例 RON 配置。
config-example:
    cargo run -p respack-config --example show_config

# 运行 respack-crypto 的加解密示例。
crypto-example:
    cargo run -p respack-crypto --example encrypt_text

# 使用 respack-archive 子 crate 根目录下的 RON 配置打包示例目录。
archive-example:
    cargo run -p respack-archive --example pack_config
    
# 检查 Rust 代码格式。
fmt:
    cargo fmt --all -- --check

# 编译整个 workspace 的所有示例。
examples:
    cargo test --workspace --examples

# 执行格式检查、编译检查和测试。
verify: fmt check test
