use super::{Error, Key, Magic, decrypt, encrypt};

const KEY_TEXT: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
const OTHER_KEY_TEXT: &str = "ffeeddccbbaa99887766554433221100ffeeddccbbaa99887766554433221100";
const MAGIC_TEXT: &str = "72737061636b7631";
const OTHER_MAGIC_TEXT: &str = "7265737061636b31";

fn key() -> Key {
    Key::from_hex(KEY_TEXT).expect("测试密钥应该合法")
}

fn other_key() -> Key {
    Key::from_hex(OTHER_KEY_TEXT).expect("测试用的另一把密钥应该合法")
}

fn magic() -> Magic {
    Magic::from_hex(MAGIC_TEXT).expect("测试格式标识应该合法")
}

fn other_magic() -> Magic {
    Magic::from_hex(OTHER_MAGIC_TEXT).expect("测试用的另一格式标识应该合法")
}

fn round_trip(text: &str) {
    let encrypted = encrypt(&key(), &magic(), text.as_bytes()).expect("加密应该成功");
    let decrypted = decrypt(&key(), &magic(), &encrypted).expect("解密应该成功");

    assert_eq!(
        String::from_utf8(decrypted).expect("明文应该是合法 UTF-8"),
        text
    );
}

#[test]
/// 测试普通 ASCII 字符串可以被正确加密并还原。
fn round_trips_ascii_string() {
    round_trip("hello respack");
}

#[test]
/// 测试空字符串可以被正确加密并还原，不会被错误地当作空密文处理。
fn round_trips_empty_string() {
    round_trip("");
}

#[test]
/// 测试包含中文和 Unicode 字符的字符串可以被正确加密并还原。
fn round_trips_unicode_string() {
    round_trip("资源文件测试：你好，respack 🚀");
}

#[test]
/// 测试同一明文重复加密时会生成不同 nonce，因此得到不同密文。
fn encrypts_with_different_nonce_each_time() {
    let plaintext = "same plaintext";
    let first = encrypt(&key(), &magic(), plaintext.as_bytes()).expect("第一次加密应该成功");
    let second = encrypt(&key(), &magic(), plaintext.as_bytes()).expect("第二次加密应该成功");

    assert_ne!(first, second);
    assert_eq!(
        String::from_utf8(decrypt(&key(), &magic(), &first).expect("第一次解密应该成功"))
            .expect("第一次明文应该是合法 UTF-8"),
        plaintext
    );
    assert_eq!(
        String::from_utf8(decrypt(&key(), &magic(), &second).expect("第二次解密应该成功"))
            .expect("第二次明文应该是合法 UTF-8"),
        plaintext
    );
}

#[test]
/// 测试使用错误密钥解密时，认证校验失败并返回 AuthenticationFailed。
fn rejects_wrong_key() {
    let encrypted = encrypt(&key(), &magic(), "secret".as_bytes()).expect("加密应该成功");
    let error = decrypt(&other_key(), &magic(), &encrypted).expect_err("错误密钥应该解密失败");

    assert!(matches!(error, Error::AuthenticationFailed));
}

#[test]
/// 测试使用错误格式标识解密时，认证校验失败并返回 AuthenticationFailed。
fn rejects_wrong_magic() {
    let encrypted = encrypt(&key(), &magic(), "secret".as_bytes()).expect("加密应该成功");
    let error = decrypt(&key(), &other_magic(), &encrypted).expect_err("错误格式标识应该解密失败");

    assert!(matches!(error, Error::AuthenticationFailed));
}

#[test]
/// 测试密文内容被修改时，认证校验失败并返回 AuthenticationFailed。
fn rejects_tampered_ciphertext() {
    let mut encrypted = encrypt(&key(), &magic(), "secret".as_bytes()).expect("加密应该成功");
    let last = encrypted.last_mut().expect("密文应该包含数据");
    *last ^= 0x01;

    let error = decrypt(&key(), &magic(), &encrypted).expect_err("篡改后的密文应该解密失败");
    assert!(matches!(error, Error::AuthenticationFailed));
}

#[test]
/// 测试长度不足以包含 nonce 和认证标签的输入返回 InvalidCiphertext。
fn rejects_short_ciphertext() {
    let error = decrypt(&key(), &magic(), &[0; 39]).expect_err("过短密文应该解密失败");

    assert!(matches!(error, Error::InvalidCiphertext));
}

#[test]
/// 测试十六进制密钥长度不足时返回 InvalidKeyLength。
fn rejects_short_key() {
    let error = Key::from_hex("001122").expect_err("长度不足的密钥应该创建失败");

    assert!(matches!(error, Error::InvalidKeyLength { .. }));
}

#[test]
/// 测试包含非法字符的密钥文本时返回 InvalidKeyText。
fn rejects_invalid_key_text() {
    let error = Key::from_hex(&"zz".repeat(32)).expect_err("非法密钥字符应该创建失败");

    assert!(matches!(error, Error::InvalidKeyText(_)));
}

#[test]
/// 测试格式标识长度不是 8 字节时返回 InvalidMagicLength。
fn rejects_invalid_magic_length() {
    let error = Magic::from_hex("727370").expect_err("长度错误的格式标识应该创建失败");

    assert!(matches!(error, Error::InvalidMagicLength { .. }));
}

#[test]
/// 测试包含非法字符的格式标识文本时返回 InvalidMagicText。
fn rejects_invalid_magic_text() {
    let error = Magic::from_hex("zzzzzzzzzzzzzzzz").expect_err("非法格式标识字符应该创建失败");

    assert!(matches!(error, Error::InvalidMagicText(_)));
}
