mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use common::test_keys;
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;

#[sqlx::test]
async fn jwks_returns_signing_key(pool: PgPool) {
    let keys = test_keys();
    let expected_kid = keys.kid.clone();

    let res = auth_server::app(keys, "http://test-issuer", pool)
        .oneshot(
            Request::builder()
                .uri("/.well-known/jwks.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);

    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    let keys = body["keys"].as_array().expect("keys must be an array");

    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0]["kid"], expected_kid.as_str());
    assert_eq!(keys[0]["alg"], "ES256");
    assert_eq!(keys[0]["kty"], "EC");
    assert!(
        keys[0].get("d").is_none(),
        "private key material must never be published"
    );
}
