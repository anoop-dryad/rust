use jsonwebtoken::{Algorithm, Validation, decode, decode_header};
use serde::Deserialize;

use super::jwks::JwksCache;

/// What we read from the token. iss/aud/exp are checked by `Validation`, so we don't need them here.
#[derive(Deserialize)]
struct Claims {
    sub: String,
    client_id: String,
    scope: String,
}

/// The authenticated caller, handed to handlers.
#[derive(Clone, Debug)]
pub struct AuthUser {
    pub sub: String,
    pub client_id: String,
    pub scopes: Vec<String>,
}

/// Why a token was rejected — for our logs only; the client just gets 401.
#[derive(Debug)]
pub enum VerifyError {
    Malformed(jsonwebtoken::errors::Error),
    NotAccessToken,
    MissingKid,
    UnknownKey(String),
    Invalid(jsonwebtoken::errors::Error),
}

pub struct Verifier {
    jwks: JwksCache,
    validation: Validation,
}

impl Verifier {
    pub fn new(jwks: JwksCache, issuer: &str, audience: &str) -> Self {
        let mut validation = Validation::new(Algorithm::ES256); // pinned — never from the token
        validation.set_issuer(&[issuer]);
        validation.set_audience(&[audience]);
        validation.set_required_spec_claims(&["exp", "iss", "aud"]);
        Self { jwks, validation }
    }

    pub async fn verify(&self, token: &str) -> Result<AuthUser, VerifyError> {
        let header = decode_header(token).map_err(VerifyError::Malformed)?;
        if header.typ.as_deref() != Some("at+jwt") {
            return Err(VerifyError::NotAccessToken);
        }
        let kid = header.kid.ok_or(VerifyError::MissingKid)?;
        let key = self
            .jwks
            .get(&kid)
            .await
            .ok_or(VerifyError::UnknownKey(kid))?;
        let claims = decode::<Claims>(token, &key, &self.validation)
            .map_err(VerifyError::Invalid)?
            .claims;

        Ok(AuthUser {
            sub: claims.sub,
            client_id: claims.client_id,
            scopes: claims.scope.split_whitespace().map(str::to_owned).collect(),
        })
    }
}
