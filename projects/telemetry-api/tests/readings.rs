use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

#[sqlx::test]
pub async fn create_readings_returns_201(pool: PgPool) {
    let app = telemetry_api::app(pool);

    let sensor = json!({"eui": "70b3d57ed0001234", "serial_id": "SN-1"});
    let (status, created_sensor) = send(&app, "POST", "/sensors", Some(sensor)).await;
    assert_eq!(status, StatusCode::CREATED);

    let reading = json!({"value":10.0});
    let id = created_sensor["id"].as_i64().unwrap();
    let uri = format!("/sensors/{id}/readings");
    let (status, _) = send(&app, "POST", &uri, Some(reading)).await;
    assert_eq!(status, StatusCode::CREATED);
}

#[sqlx::test]
pub async fn create_readings_returns_400(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let reading = json!({"value":-109.0});
    let uri = format!("/sensors/10/readings");
    let (status, _) = send(&app, "POST", &uri, Some(reading)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
pub async fn create_readings_returns_404(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let reading = json!({"value":19.0});
    let uri = format!("/sensors/10/readings");
    let (status, _) = send(&app, "POST", &uri, Some(reading)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn list_readings_respect_limit_and_returns_200(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    let uri = format!("/sensors/{id}/readings");
    for i in 1..=10 {
        let reading = json!({"value": f64::from(i*8)});
        let (status, _) = send(&app, "POST", &uri, Some(reading)).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let list_uri = format!("/sensors/{id}/readings");
    let (status, list) = send(&app, "GET", &format!("{list_uri}?limit=5"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 5);
}

#[sqlx::test]
async fn list_readings_limit_zero_returns_400(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    let uri = format!("/sensors/{id}/readings");
    for i in 1..=10 {
        let reading = json!({"value": f64::from(i*8)});
        let (status, _) = send(&app, "POST", &uri, Some(reading)).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let list_uri = format!("/sensors/{id}/readings");
    let (status, _) = send(&app, "GET", &format!("{list_uri}?limit=0"), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn list_readings_limit_negative_returns_400(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    let uri = format!("/sensors/{id}/readings");
    for i in 1..=10 {
        let reading = json!({"value": f64::from(i*8)});
        let (status, _) = send(&app, "POST", &uri, Some(reading)).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let list_uri = format!("/sensors/{id}/readings");
    let (status, _) = send(&app, "GET", &format!("{list_uri}?limit=-5"), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn list_readings_limit_as_alphabet_returns_400(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    let uri = format!("/sensors/{id}/readings");
    for i in 1..=10 {
        let reading = json!({"value": f64::from(i*8)});
        let (status, _) = send(&app, "POST", &uri, Some(reading)).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let list_uri = format!("/sensors/{id}/readings");
    let (status, _) = send(&app, "GET", &format!("{list_uri}?limit=abc"), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn list_readings_invalid_sensor_returns_404(pool: PgPool) {
    let app = telemetry_api::app(pool);

    let list_uri = format!("/sensors/999/readings");
    let (status, _) = send(&app, "GET", &format!("{list_uri}?limit=5"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn list_readings_invalid_sensor_id_type_returns_400(pool: PgPool) {
    let app = telemetry_api::app(pool);

    let list_uri = format!("/sensors/abc/readings");
    let (status, _) = send(&app, "GET", &format!("{list_uri}?limit=5"), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn stats_readings_validation(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let id = create_sensor(&app, "70b3d57ed0001234", "SN-1").await;
    let uri = format!("/sensors/{id}/readings");
    for i in 1..=10 {
        let reading = json!({"value": f64::from(i*8)});
        let (status, _) = send(&app, "POST", &uri, Some(reading)).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let stats_uri = format!("/sensors/{id}/stats");
    let (status, stats) = send(&app, "GET", &stats_uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stats["total_readings"].as_i64(), Some(10));
    assert_eq!(stats["average"].as_f64(), Some(44.0));
}

#[sqlx::test]
async fn stats_readings_sensor_not_found_expectes_404(pool: PgPool) {
    let app = telemetry_api::app(pool);
    let stats_uri = format!("/sensors/999/stats");
    let (status, _) = send(&app, "GET", &stats_uri, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

async fn create_sensor(app: &Router, eui: &str, serial: &str) -> i64 {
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

async fn send(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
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
