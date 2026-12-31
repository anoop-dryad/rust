mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
    response::Response,
};
use serde_json::json;
use sqlx::PgPool;
use tower::ServiceExt;

/// A protected route. The sensor doesn't exist: a 401 means auth rejected the request,
/// a 404 means auth PASSED and the handler ran.
const PROTECTED: &str = "/sensors/999999/readings";

async fn call(pool: PgPool, uri: &str, authorization: Option<&str>) -> Response {
    let mut req = Request::builder().uri(uri);
    if let Some(value) = authorization {
        req = req.header(header::AUTHORIZATION, value);
    }
    common::test_app(pool)
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

fn assert_invalid_token(res: &Response) {
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        res.headers()[header::WWW_AUTHENTICATE],
        r#"Bearer error="invalid_token""#
    );
}

// ---------- the control: proves the helpers make tokens the API accepts ----------

#[sqlx::test]
async fn valid_token_passes_auth(pool: PgPool) {
    let res = call(pool, PROTECTED, Some(&common::bearer())).await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND); // handler ran: unknown sensor
}

#[sqlx::test]
async fn bearer_scheme_is_case_insensitive(pool: PgPool) {
    let token = common::sign(&common::valid_claims());
    let res = call(pool, PROTECTED, Some(&format!("bearer {token}"))).await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn health_needs_no_token(pool: PgPool) {
    let res = call(pool, "/health", None).await;
    assert_eq!(res.status(), StatusCode::OK);
}

// ---------- missing or unusable header ----------

#[sqlx::test]
async fn no_token_returns_401(pool: PgPool) {
    let res = call(pool, PROTECTED, None).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(res.headers()[header::WWW_AUTHENTICATE], "Bearer");
}

#[sqlx::test]
async fn non_bearer_scheme_returns_401(pool: PgPool) {
    let res = call(pool, PROTECTED, Some("Basic dXNlcjpwYXNz")).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(res.headers()[header::WWW_AUTHENTICATE], "Bearer");
}

#[sqlx::test]
async fn garbage_token_returns_401(pool: PgPool) {
    let res = call(pool, PROTECTED, Some("Bearer garbage")).await;
    assert_invalid_token(&res);
}

// ---------- header problems ----------

#[sqlx::test]
async fn wrong_typ_returns_401(pool: PgPool) {
    let token = common::sign_with(
        &common::valid_claims(),
        "JWT",
        common::test_kid(),
        common::test_key(),
    );
    assert_invalid_token(&call(pool, PROTECTED, Some(&bearer(&token))).await);
}

#[sqlx::test]
async fn unknown_kid_returns_401(pool: PgPool) {
    let token = common::sign_with(
        &common::valid_claims(),
        "at+jwt",
        "no-such-key",
        common::test_key(),
    );
    assert_invalid_token(&call(pool, PROTECTED, Some(&bearer(&token))).await);
}

#[sqlx::test]
async fn forged_signature_returns_401(pool: PgPool) {
    // right kid, wrong key: what an attacker without the private key would produce
    let token = common::sign_with(
        &common::valid_claims(),
        "at+jwt",
        common::test_kid(),
        &common::foreign_key(),
    );
    assert_invalid_token(&call(pool, PROTECTED, Some(&bearer(&token))).await);
}

// ---------- claim problems ----------

#[sqlx::test]
async fn wrong_audience_returns_401(pool: PgPool) {
    let mut claims = common::valid_claims();
    claims["aud"] = json!("billing-api");
    assert_invalid_token(&call(pool, PROTECTED, Some(&bearer(&common::sign(&claims)))).await);
}

#[sqlx::test]
async fn missing_audience_returns_401(pool: PgPool) {
    let mut claims = common::valid_claims();
    claims.as_object_mut().unwrap().remove("aud");
    assert_invalid_token(&call(pool, PROTECTED, Some(&bearer(&common::sign(&claims)))).await);
}

#[sqlx::test]
async fn wrong_issuer_returns_401(pool: PgPool) {
    let mut claims = common::valid_claims();
    claims["iss"] = json!("http://evil.example");
    assert_invalid_token(&call(pool, PROTECTED, Some(&bearer(&common::sign(&claims)))).await);
}

#[sqlx::test]
async fn missing_issuer_returns_401(pool: PgPool) {
    let mut claims = common::valid_claims();
    claims.as_object_mut().unwrap().remove("iss");
    assert_invalid_token(&call(pool, PROTECTED, Some(&bearer(&common::sign(&claims)))).await);
}

#[sqlx::test]
async fn expired_token_returns_401(pool: PgPool) {
    let mut claims = common::valid_claims();
    claims["exp"] = json!(jiff::Timestamp::now().as_second() - 120); // beyond the 60 s leeway
    assert_invalid_token(&call(pool, PROTECTED, Some(&bearer(&common::sign(&claims)))).await);
}
