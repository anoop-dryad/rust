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
        "iss": ISSUER, "aud": AUDIENCE, "sub": "uplinks-worker", "client_id": "uplinks-worker",
        "scope": "readings:read readings:write", "iat": now, "exp": now + 300, "jti": "test",
    })
}

/// "Authorization" header value with a valid token.
pub fn bearer() -> String {
    format!("Bearer {}", sign(&valid_claims()))
}

/// Sign claims exactly like auth-server does (ES256, typ at+jwt, kid).
pub fn sign(claims: &Value) -> String {
    let mut header = Header::new(Algorithm::ES256);
    header.typ = Some("at+jwt".to_owned());
    header.kid = Some(TEST_KEY.kid.clone());
    encode(&header, claims, &TEST_KEY.encoding).expect("sign test token")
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
pub async fn create_sensor(app: &Router, eui: &str, serial: &str) -> i64 {
    let (status, body) = send(
        app,
        "POST",
        "/sensors",
        Some(json!({"eui": eui, "serial_id": serial})),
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
