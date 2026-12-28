use auth_server::Keys;
use p256::SecretKey;
use p256::elliptic_curve::Generate;
use p256::pkcs8::{EncodePrivateKey, LineEnding};
use std::sync::LazyLock;

/// One signing key for the whole test binary, generated on first use.
static TEST_PEM: LazyLock<String> = LazyLock::new(|| {
    SecretKey::generate()
        .to_pkcs8_pem(LineEnding::LF)
        .expect("failed to encode test key")
        .to_string()
});

pub fn test_keys() -> Keys {
    Keys::from_pem(TEST_PEM.as_bytes())
}
