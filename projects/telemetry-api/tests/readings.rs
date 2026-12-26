mod common;
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{add_readings, create_sensor, send};

#[sqlx::test]
async fn create_readings_returns_201(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    let reading = json!({"value":10.0});
    let uri = format!("/sensors/{id}/readings");
    let (status, _) = send(&app, "POST", &uri, Some(reading)).await;
    assert_eq!(status, StatusCode::CREATED);
}

#[sqlx::test]
async fn negative_reading_returns_400(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    let (status, _) = send(
        &app,
        "POST",
        &format!("/sensors/{id}/readings"),
        Some(json!({"value": -109.0})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
#[sqlx::test]
async fn create_readings_returns_404(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let reading = json!({"value":19.0});
    let (status, _) = send(&app, "POST", "/sensors/10/readings", Some(reading)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn list_readings_respect_limit_and_returns_200(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    add_readings(&app, id, &[2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]).await;

    let uri = format!("/sensors/{id}/readings");
    let (status, list) = send(&app, "GET", &format!("{uri}?limit=5"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 5);
}

#[sqlx::test]
async fn list_readings_limit_zero_returns_400(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    let uri = format!("/sensors/{id}/readings");
    let (status, _) = send(&app, "GET", &format!("{uri}?limit=0"), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn list_readings_limit_negative_returns_400(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    let uri = format!("/sensors/{id}/readings");
    let (status, _) = send(&app, "GET", &format!("{uri}?limit=-5"), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn list_readings_limit_as_alphabet_returns_400(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    let uri = format!("/sensors/{id}/readings");
    let (status, _) = send(&app, "GET", &format!("{uri}?limit=abc"), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn list_readings_invalid_sensor_returns_404(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let (status, _) = send(&app, "GET", "/sensors/999/readings?limit=5", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn list_readings_invalid_since_returns_400(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    let uri = format!("/sensors/{id}/readings");
    let (status, _) = send(&app, "GET", &format!("{uri}?since=yesterday"), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn list_readings_invalid_sensor_id_type_returns_400(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let (status, _) = send(&app, "GET", "/sensors/abc/readings?limit=5", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn stats_returns_count_and_average(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    add_readings(&app, id, &[2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]).await;
    let uri = format!("/sensors/{id}/stats");
    let (status, stats) = send(&app, "GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stats["total_readings"].as_i64(), Some(8));
    assert_eq!(stats["average"].as_f64(), Some(5.5));
}

#[sqlx::test]
async fn stats_readings_sensor_not_found_expects_404(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let (status, _) = send(&app, "GET", "/sensors/999/stats", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn stats_with_no_readings_returns_null_average(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    let uri = format!("/sensors/{id}/stats");
    let (status, stats) = send(&app, "GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stats["total_readings"].as_i64(), Some(0));
    assert_eq!(stats.get("average"), Some(&Value::Null));
}
