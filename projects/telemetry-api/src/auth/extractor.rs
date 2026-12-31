use axum::{
    extract::FromRequestParts,
    http::{StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};

use super::verifier::AuthUser;
use crate::{error::AppError, state::AppState};

/// Why the request was rejected. Both are 401; only the challenge header differs (RFC 6750).
pub enum AuthRejection {
    MissingToken,
    InvalidToken,
}

impl IntoResponse for AuthRejection {
    fn into_response(self) -> Response {
        let challenge = match self {
            Self::MissingToken => "Bearer",
            Self::InvalidToken => r#"Bearer error="invalid_token""#,
        };
        (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, challenge)],
        )
            .into_response()
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AuthRejection;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // Already validated earlier in this request (by the middleware)? Reuse it.
        if let Some(user) = parts.extensions.get::<AuthUser>() {
            return Ok(user.clone());
        }

        // "Authorization: Bearer <token>" — the scheme name is case-insensitive
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split_once(' '))
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .map(|(_, token)| token.trim())
            .ok_or(AuthRejection::MissingToken)?;

        let user = state.verifier.verify(token).await.map_err(|e| {
            tracing::debug!(error = ?e, "token rejected");
            AuthRejection::InvalidToken
        })?;

        parts.extensions.insert(user.clone());
        Ok(user)
    }
}

impl AuthUser {
    /// 403 unless the token carries `scope`. Call before touching any resource.
    pub fn require_scope(&self, scope: &'static str) -> Result<(), AppError> {
        if self.scopes.iter().any(|s| s == scope) {
            Ok(())
        } else {
            Err(AppError::InsufficientScope(scope))
        }
    }
}
