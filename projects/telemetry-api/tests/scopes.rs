mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
    response::Response,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

/// No sensor, site or org is created in these tests: the scope check runs before any
/// database access, so a 403 must come back even for ids that don't exist.
const SENSOR: &str = "/sensors/999999";

async fn send(
    pool: PgPool,
    method: Method,
    uri: &str,
    scopes: &str,
    body: Option<Value>,
) -> Response {
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, common::bearer_with_scopes(scopes));

    let body = match body {
        Some(json) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };

    common::test_app(pool)
        .oneshot(req.body(body).unwrap())
        .await
        .unwrap()
}

/// A body the `Json` extractor accepts — so the request reaches the handler's scope check.
fn new_sensor_body() -> Value {
    json!({ "eui": "0102030405060708", "serial_id": "scope-test", "site_id": 999999 })
}

fn new_reading_body() -> Value {
    json!({ "value": 1.0 })
}

// ---------- each route demands its own scope ----------

#[sqlx::test]
async fn create_sensor_requires_sensors_write(pool: PgPool) {
    let res = send(
        pool,
        Method::POST,
        "/sensors",
        "readings:read readings:write",
        Some(new_sensor_body()),
    )
    .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn create_reading_requires_readings_write(pool: PgPool) {
    let uri = format!("{SENSOR}/readings");
    let res = send(
        pool,
        Method::POST,
        &uri,
        "readings:read sensors:write",
        Some(new_reading_body()),
    )
    .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn list_requires_readings_read(pool: PgPool) {
    // write does not imply read
    let uri = format!("{SENSOR}/readings");
    let res = send(
        pool,
        Method::GET,
        &uri,
        "readings:write sensors:write",
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn stats_requires_readings_read(pool: PgPool) {
    let uri = format!("{SENSOR}/stats");
    let res = send(
        pool,
        Method::GET,
        &uri,
        "readings:write sensors:write",
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

// ---------- the shape of the 403 ----------

#[sqlx::test]
async fn forbidden_response_names_the_missing_scope(pool: PgPool) {
    let uri = format!("{SENSOR}/readings");
    let res = send(pool, Method::GET, &uri, "readings:write", None).await;

    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        res.headers()[header::WWW_AUTHENTICATE],
        r#"Bearer error="insufficient_scope", scope="readings:read""#
    );
}

// ---------- the order: scope before visibility ----------

#[sqlx::test]
async fn scope_is_checked_before_visibility(pool: PgPool) {
    // the sensor doesn't exist: if visibility ran first, this would be 404
    let uri = format!("{SENSOR}/readings");
    let res = send(pool, Method::GET, &uri, "readings:write", None).await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn matching_scope_passes_to_the_handler(pool: PgPool) {
    // the control: with the right scope, the same request reaches the visibility check → 404
    let uri = format!("{SENSOR}/readings");
    let res = send(pool, Method::GET, &uri, "readings:read", None).await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}
