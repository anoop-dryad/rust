use jsonwebtoken::{
    Algorithm, EncodingKey,
    jwk::{Jwk, JwkSet, ThumbprintHash},
};

pub struct Keys {
    pub signing_key: EncodingKey, // private: signs tokens, never leaves the server
    pub kid: String,              // goes into every token header
    pub jwks: JwkSet,             // public: served at /.well-known/jwks.json
}

impl Keys {
    pub fn from_pem(pem: &[u8]) -> Self {
        let signing_key =
            EncodingKey::from_ec_pem(&pem).expect("not a valid EC private key (PEM, PKCS#8)");

        let mut jwk =
            Jwk::from_encoding_key(&signing_key, Algorithm::ES256).expect("failed to build JWK");
        let kid = jwk
            .thumbprint(ThumbprintHash::SHA256)
            .expect("failed to compute Thumbprint");
        jwk.common.key_id = Some(kid.clone());

        Self {
            signing_key,
            kid,
            jwks: JwkSet { keys: vec![jwk] },
        }
    }
    pub fn load(path: &str) -> Self {
        let pem = std::fs::read(path).unwrap_or_else(|e| panic!("failed to read {path}: {e}"));
        Self::from_pem(&pem)
    }
}
