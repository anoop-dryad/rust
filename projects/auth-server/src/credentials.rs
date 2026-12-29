use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::Rng;
use std::sync::LazyLock;

/// A hash that no real secret matches. Used so an unknown client costs the same time as a wrong secret.
static DUMMY_HASH: LazyLock<String> = LazyLock::new(|| {
    Argon2::default()
        .hash_password(b"dummy-secret-never-matches")
        .unwrap()
        .to_string()
});

/// `n` random bytes, encoded as URL-safe base64 (no padding).
fn random_b64(n: usize) -> String {
    let mut bytes = vec![0u8; n];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Client secret: 256 random bits, a credential, must be unguessable.
pub fn generate_secret() -> String {
    random_b64(32)
}

pub fn hash_secret(secret: &str) -> String {
    Argon2::default()
        .hash_password(secret.as_bytes()) // generates its own random salt
        .expect("hashing failed")
        .to_string() // "$argon2id$v=19$m=19456,t=2,p=1$<salt>$<hash>"
}
pub async fn verify_secret(secret: String, stored_hash: Option<String>) -> bool {
    let known = stored_hash.is_some();
    tokio::task::spawn_blocking(move || {
        let hash = stored_hash.unwrap_or_else(|| DUMMY_HASH.clone());
        let parsed = PasswordHash::new(&hash).expect("stored hash is not a valid PHC string");
        let ok = Argon2::default()
            .verify_password(secret.as_bytes(), &parsed)
            .is_ok();
        ok && known
    })
    .await
    .expect("verification task panicked")
}

/// Token id (`jti`): 128 random bits, only needs to be unique.
pub fn generate_token_id() -> String {
    random_b64(16)
}
