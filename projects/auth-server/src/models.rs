use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct ClientCredentials {
    pub grant_type: String,
    pub client_id: String,
    pub client_secret: String,
    pub scope: Option<String>,
    pub audience: String,
}

#[derive(Serialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    pub scope: String,
}

#[derive(Serialize, Deserialize)]
pub struct AccessClaims {
    pub iss: String,   // who issued it: our issuer, from state
    pub sub: String,   // who it's about: the client itself
    pub aud: String,   // which API it's for: the requested audience
    pub iat: i64,      // issued at (Unix seconds)
    pub exp: i64,      // expires at = iat + lifetime
    pub scope: String, // space-separated, exactly what was requested (and allowed)
    pub client_id: String,
    pub jti: String, // unique token id
}
