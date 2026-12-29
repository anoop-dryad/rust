use auth_server::Keys;
use p256::SecretKey;
use p256::elliptic_curve::Generate;
use p256::pkcs8::{EncodePrivateKey, LineEnding};
use std::sync::LazyLock;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use serde_json::Value;
use tower::ServiceExt;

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

#[allow(dead_code)]
pub async fn post_form(app: &Router, uri: &str, fields: &[(&str, &str)]) -> (StatusCode, Value) {
    let body = serde_urlencoded::to_string(fields).unwrap(); // handles escaping of spaces, '+', etc.
    let req = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let value = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, value)
}

#[allow(dead_code)]
/// POST /token with client credentials. Returns (status, JSON body).
pub async fn request_token(
    app: &Router,
    client_id: &str,
    secret: &str,
    scope: &str,
    audience: &str,
) -> (StatusCode, Value) {
    post_form(
        app,
        "/token",
        &[
            ("grant_type", "client_credentials"),
            ("client_id", client_id),
            ("client_secret", secret),
            ("scope", scope),
            ("audience", audience),
        ],
    )
    .await
}

#[allow(dead_code)]
/// GET a JSON endpoint. Returns (status, JSON body).
pub async fn get_json(app: &Router, uri: &str) -> (StatusCode, Value) {
    let req = Request::builder().uri(uri).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}
