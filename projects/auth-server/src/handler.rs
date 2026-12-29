use crate::{
    credentials,
    discovery::Discovery,
    error::OAuthError,
    models::{AccessClaims, ClientCredentials, TokenResponse},
    repo,
    state::AppState,
};
use axum::{Form, Json, extract::State, http::header, response::IntoResponse};
use jsonwebtoken::{Algorithm, Header, jwk::JwkSet};

const TOKEN_LIFETIME_SECS: i64 = 300; // 5 minutes

pub async fn jwks(State(state): State<AppState>) -> Json<JwkSet> {
    Json(state.keys.jwks.clone())
}

pub async fn document(State(state): State<AppState>) -> Json<Discovery> {
    Json(Discovery::new(&state.issuer))
}

/*
curl -i -X POST localhost:2000/token \
  --data-urlencode grant_type=client_credentials \
  --data-urlencode client_id=uplinks-worker \
  --data-urlencode client_secret='<paste-secret>' \
  --data-urlencode scope=readings:write \
  --data-urlencode audience=telemetry-api
*/
pub async fn token(
    State(state): State<AppState>,
    Form(req): Form<ClientCredentials>,
) -> Result<impl IntoResponse, OAuthError> {
    // 1. Only one grant type is supported
    if req.grant_type != "client_credentials" {
        return Err(OAuthError::UnsupportedGrantType);
    }

    // 2. Scope must be present and not empty → split it into a list
    let requested_scopes: Vec<&str> = match req.scope.as_deref() {
        Some(s) if !s.trim().is_empty() => s.split_whitespace().collect(),
        _ => return Err(OAuthError::InvalidRequest),
    };

    // 3. The client must exist (and not be disabled) and the secret must match
    let row = repo::find_client(&state.pool, &req.client_id).await?;
    let stored_hash = row.as_ref().map(|r| r.secret_hash.clone());
    if !credentials::verify_secret(req.client_secret, stored_hash).await {
        return Err(OAuthError::InvalidClient);
    }
    let Some(row) = row else {
        return Err(OAuthError::InvalidClient);
    };

    // 4. The requested audience must be allowed for this client
    if !row.allowed_audiences.contains(&req.audience) {
        return Err(OAuthError::InvalidTarget);
    }

    // 5. Every requested scope must be allowed for this client
    let all_allowed = requested_scopes
        .iter()
        .all(|s| row.allowed_scopes.iter().any(|allowed| allowed == s));
    if !all_allowed {
        return Err(OAuthError::InvalidScope);
    }

    let now = jiff::Timestamp::now().as_second();
    let claims = AccessClaims {
        iss: state.issuer.to_string(),
        sub: row.client_id.clone(),
        aud: req.audience.clone(),
        iat: now,
        exp: now + TOKEN_LIFETIME_SECS,
        scope: requested_scopes.join(" "),
        client_id: row.client_id.clone(),
        jti: credentials::generate_token_id(),
    };

    let mut jwt_header = Header::new(Algorithm::ES256);
    jwt_header.typ = Some("at+jwt".to_string());
    jwt_header.kid = Some(state.keys.kid.clone());

    let access_token = jsonwebtoken::encode(&jwt_header, &claims, &state.keys.signing_key)
        .map_err(|e| OAuthError::Internal(format!("signing failed: {e}")))?;

    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(TokenResponse {
            access_token,
            token_type: "Bearer",
            expires_in: TOKEN_LIFETIME_SECS,
            scope: claims.scope,
        }),
    ))
}
