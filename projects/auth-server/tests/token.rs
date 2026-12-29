mod common;
use axum::http::StatusCode;
use common::{get_json, post_form, request_token, test_keys};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use serde::Deserialize;
use sqlx::PgPool;

/// The claims a consumer cares about. Defined here, not imported from auth-server,
/// to prove the token works for a consumer that shares no code with the issuer (ADR-003).
#[derive(Deserialize)]
struct Claims {
    sub: String,
    scope: String,
    client_id: String,
}

#[sqlx::test]
async fn wrong_secret_is_rejected(pool: PgPool) {
    auth_server::create_client(
        &pool,
        "uplinks-worker",
        &["readings:write".into()],
        &["telemetry-api".into()],
    )
    .await
    .unwrap();
    let app = auth_server::app(test_keys(), "http://test-issuer", pool);

    let (status, body) = post_form(
        &app,
        "/token",
        &[
            ("grant_type", "client_credentials"),
            ("client_id", "uplinks-worker"),
            ("client_secret", "not-the-real-secret"),
            ("scope", "readings:write"),
            ("audience", "telemetry-api"),
        ],
    )
    .await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "invalid_client");
}

#[sqlx::test]
async fn valid_client_gets_token(pool: PgPool) {
    let secret = auth_server::create_client(
        &pool,
        "uplinks-worker",
        &["readings:write".into()],
        &["telemetry-api".into()],
    )
    .await
    .unwrap();
    let app = auth_server::app(test_keys(), "http://test-issuer", pool);

    let (status, _) = post_form(
        &app,
        "/token",
        &[
            ("grant_type", "client_credentials"),
            ("client_id", "uplinks-worker"),
            ("client_secret", &secret),
            ("scope", "readings:write"),
            ("audience", "telemetry-api"),
        ],
    )
    .await;

    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn issued_token_validates_against_published_jwks(pool: PgPool) {
    let secret = auth_server::create_client(
        &pool,
        "uplinks-worker",
        &["readings:write".into()],
        &["telemetry-api".into()],
    )
    .await
    .unwrap();
    let app = auth_server::app(test_keys(), "http://test-issuer", pool);

    let (status, body) = request_token(
        &app,
        "uplinks-worker",
        &secret,
        "readings:write",
        "telemetry-api",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["token_type"], "Bearer");
    let token = body["access_token"]
        .as_str()
        .expect("access_token must be a string");

    // Like an API would: fetch the public keys…
    let (_, jwks) = get_json(&app, "/.well-known/jwks.json").await;
    let jwks: JwkSet = serde_json::from_value(jwks).unwrap();

    // …find the key named in the token header…
    let header = decode_header(token).unwrap();
    assert_eq!(header.typ.as_deref(), Some("at+jwt"));
    let kid = header.kid.expect("token must carry a kid");
    let jwk = jwks.find(&kid).expect("kid must be published in the JWKS");

    // …and validate with the algorithm, issuer and audience pinned.
    let mut validation = Validation::new(Algorithm::ES256);
    validation.set_issuer(&["http://test-issuer"]);
    validation.set_audience(&["telemetry-api"]);
    let data = decode::<Claims>(token, &DecodingKey::from_jwk(jwk).unwrap(), &validation).unwrap();

    assert_eq!(data.claims.sub, "uplinks-worker");
    assert_eq!(data.claims.client_id, "uplinks-worker");
    assert_eq!(data.claims.scope, "readings:write");
}

#[sqlx::test]
async fn disallowed_scope_is_rejected(pool: PgPool) {
    let secret = auth_server::create_client(
        &pool,
        "uplinks-worker",
        &["readings:write".into()],
        &["telemetry-api".into()],
    )
    .await
    .unwrap();
    let app = auth_server::app(test_keys(), "http://test-issuer", pool);

    let (status, body) = request_token(
        &app,
        "uplinks-worker",
        &secret,
        "readings:write readings:read",
        "telemetry-api",
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "invalid_scope");
}
