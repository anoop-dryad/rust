use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use jsonwebtoken::{
    Algorithm, EncodingKey, Header, encode,
    jwk::{Jwk, JwkSet, ThumbprintHash},
};
use p256::{
    SecretKey,
    elliptic_curve::Generate,
    pkcs8::{EncodePrivateKey, LineEnding},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::LazyLock;
use telemetry_api::{JwksCache, Verifier};
use tower::ServiceExt;

use crate::common;

pub const ISSUER: &str = "http://test-issuer";
pub const AUDIENCE: &str = "telemetry-api";
/// The client_id in every token from `valid_claims()`.
pub const TEST_CLIENT: &str = "uplinks-worker";

struct TestKey {
    encoding: EncodingKey,
    kid: String,
    jwks: JwkSet,
}

/// One key per test binary — plays the role of auth-server's signing key.
static TEST_KEY: LazyLock<TestKey> = LazyLock::new(|| {
    let pem = SecretKey::generate()
        .to_pkcs8_pem(LineEnding::LF)
        .expect("encode test key");
    let encoding = EncodingKey::from_ec_pem(pem.as_bytes()).expect("parse test key");
    let mut jwk = Jwk::from_encoding_key(&encoding, Algorithm::ES256).expect("build jwk");
    let kid = jwk.thumbprint(ThumbprintHash::SHA256).expect("thumbprint");
    jwk.common.key_id = Some(kid.clone());
    TestKey {
        encoding,
        kid,
        jwks: JwkSet { keys: vec![jwk] },
    }
});

pub fn test_app(pool: PgPool) -> axum::Router {
    let jwks = JwksCache::with_keys("http://jwks.invalid", TEST_KEY.jwks.clone());
    telemetry_api::app(pool, Verifier::new(jwks, ISSUER, AUDIENCE))
}

/// Claims of a valid token; tests change one field to make it invalid.
pub fn valid_claims() -> Value {
    let now = jiff::Timestamp::now().as_second();
    json!({
        "iss": ISSUER, "aud": AUDIENCE, "sub": TEST_CLIENT, "client_id": TEST_CLIENT,
        "scope": "readings:read readings:write sensors:write", "iat": now, "exp": now + 300, "jti": "test",
    })
}

/// "Authorization" header value with a valid token.
pub fn bearer() -> String {
    format!("Bearer {}", sign(&valid_claims()))
}

/// Sign exactly like auth-server: ES256, typ at+jwt, our kid, our key.
pub fn sign(claims: &Value) -> String {
    sign_with(claims, "at+jwt", &TEST_KEY.kid, &TEST_KEY.encoding)
}

/// Sign with control over the header and key — for tests that need a *bad* token.
pub fn sign_with(claims: &Value, typ: &str, kid: &str, key: &EncodingKey) -> String {
    let mut header = Header::new(Algorithm::ES256);
    header.typ = Some(typ.to_owned());
    header.kid = Some(kid.to_owned());
    encode(&header, claims, key).expect("sign test token")
}

#[allow(dead_code)]
/// Our kid and key, for tests that use `sign_with` but only change one thing.
pub fn test_kid() -> &'static str {
    &TEST_KEY.kid
}

#[allow(dead_code)]
pub fn test_key() -> &'static EncodingKey {
    &TEST_KEY.encoding
}

#[allow(dead_code)]
/// A key auth-server never published — simulates a forged token.
pub fn foreign_key() -> EncodingKey {
    let pem = SecretKey::generate()
        .to_pkcs8_pem(LineEnding::LF)
        .expect("encode key");
    EncodingKey::from_ec_pem(pem.as_bytes()).expect("parse key")
}

#[allow(dead_code)]
pub async fn add_readings(app: &Router, sensor_id: i64, values: &[f64]) {
    for &v in values {
        let (status, _) = send(
            app,
            "POST",
            &format!("/sensors/{sensor_id}/readings"),
            Some(json!({"value": v})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }
}
#[allow(dead_code)]
pub async fn create_sensor(app: &Router, site_id: i64, eui: &str, serial: &str) -> i64 {
    let (status, body) = send(
        app,
        "POST",
        "/sensors",
        Some(json!({"eui": eui, "serial_id": serial, "site_id":site_id})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    body["id"].as_i64().unwrap()
}

#[allow(dead_code)]
pub async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", common::bearer());
    let body = match body {
        Some(v) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    // JSON if it parses, otherwise the plain-text body (extractor rejections)
    let value = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, value)
}

#[allow(dead_code)]
pub async fn insert_readings(pool: &PgPool, sensor_id: i64, count: i32) {
    sqlx::query(
        "INSERT INTO readings (sensor_id, value)
         SELECT $1, g::float8 FROM generate_series(1, $2) AS g",
    )
    .bind(sensor_id)
    .bind(count)
    .execute(pool)
    .await
    .unwrap();
}

#[allow(dead_code)]
pub async fn insert_reading_at(pool: &PgPool, sensor_id: i64, value: f64, received_at: &str) {
    sqlx::query(
        "INSERT INTO readings (sensor_id, value, received_at) VALUES ($1, $2, $3::timestamptz)",
    )
    .bind(sensor_id)
    .bind(value)
    .bind(received_at)
    .execute(pool)
    .await
    .unwrap();
}

#[allow(dead_code)]
pub fn values(list: &serde_json::Value) -> Vec<f64> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|r| r["value"].as_f64().unwrap())
        .collect()
}

#[allow(dead_code)]
pub async fn insert_org(pool: &PgPool, parent: Option<i64>, name: &str) -> i64 {
    sqlx::query_scalar("INSERT INTO organizations (parent_id, name) VALUES ($1, $2) RETURNING id")
        .bind(parent)
        .bind(name)
        .fetch_one(pool)
        .await
        .expect("insert organization")
}

#[allow(dead_code)]
pub async fn insert_site(pool: &PgPool, organization_id: i64, name: &str) -> i64 {
    sqlx::query_scalar("INSERT INTO sites (organization_id, name) VALUES ($1, $2) RETURNING id")
        .bind(organization_id)
        .bind(name)
        .fetch_one(pool)
        .await
        .expect("insert site")
}

#[allow(dead_code)]
pub async fn assign_client(pool: &PgPool, client_id: &str, organization_id: i64) {
    sqlx::query("INSERT INTO client_organizations (client_id, organization_id) VALUES ($1, $2)")
        .bind(client_id)
        .bind(organization_id)
        .execute(pool)
        .await
        .expect("assign client");
}

#[allow(dead_code)]
/// For tests that don't care about tenancy: a root org with one site, the test client assigned to root.
pub async fn default_site(pool: &PgPool) -> i64 {
    let root = insert_org(pool, None, "root").await;
    assign_client(pool, TEST_CLIENT, root).await;
    insert_site(pool, root, "test-site").await
}

#[allow(dead_code)]
/// A valid token carrying exactly these scopes (space-separated).
pub fn bearer_with_scopes(scopes: &str) -> String {
    let mut claims = valid_claims();
    claims["scope"] = json!(scopes);
    format!("Bearer {}", sign(&claims))
}
