mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use common::test_keys;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

#[sqlx::test]
async fn discovery_lists_endpoints_for_the_issuer(pool: PgPool) {
    let keys = test_keys();
    let issuer = "http://test-issuer";

    let res = auth_server::app(keys, issuer, pool)
        .oneshot(
            Request::builder()
                .uri("/.well-known/openid-configuration")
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
    assert_eq!(
        body,
        json!({
            "issuer": issuer,
            "jwks_uri": format!("{issuer}/.well-known/jwks.json"),
            "token_endpoint": format!("{issuer}/token"),
            "grant_types_supported": ["client_credentials"],
            "token_endpoint_auth_methods_supported": ["client_secret_post"],
            "id_token_signing_alg_values_supported": ["ES256"]
        })
    );
}

#[sqlx::test]
async fn issuer_trailing_slash_is_trimmed(pool: PgPool) {
    let keys = test_keys();
    let issuer = "http://test-issuer/";

    let res = auth_server::app(keys, issuer, pool)
        .oneshot(
            Request::builder()
                .uri("/.well-known/openid-configuration")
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
    assert_eq!(body["issuer"], "http://test-issuer");
    assert_eq!(body["jwks_uri"], "http://test-issuer/.well-known/jwks.json");
    assert_eq!(body["token_endpoint"], "http://test-issuer/token");
}
