# respack-crypto

处理字节数据的 XChaCha20-Poly1305 加解密，不处理文件、路径、RON、压缩或归档。

## API

```rust
use respack_crypto::{decrypt, encrypt, Key, Magic};

let key = Key::from_hex(
    "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff",
)?;
let magic = Magic::from_hex("72737061636b7631")?;
let ciphertext = encrypt(&key, &magic, b"hello")?;
let plaintext = decrypt(&key, &magic, &ciphertext)?;
assert_eq!(plaintext, b"hello");
```

- `Key::from_bytes([u8; 32])`、`Key::from_hex(&str)`：创建 32 字节密钥；
- `Magic::from_hex(&str)`：创建 8 字节格式标识；
- `encrypt(&Key, &Magic, &[u8])`：生成随机 nonce 并加密；
- `decrypt(&Key, &Magic, &[u8])`：验证并解密；
- `Error`：输入、认证、随机数和加解密错误。

每次加密使用新的随机 nonce，因此同一明文不会固定对应同一密文。
密文被修改、密钥错误或格式标识错误时，解密失败且不返回部分明文。

`Key` 的 `Debug` 输出会脱敏，`Display` 输出完整十六进制值。根 `respack` 不重新导出
这些底层接口，应用通常通过 RON 配置间接使用它们。

## 依赖和示例

- `chacha20poly1305`：加密算法；
- `getrandom`：随机 nonce；
- `hex`：解析十六进制值；
- `zeroize`：清理密钥内存；
- `thiserror`：错误类型。

```bash
just crypto-example
```
