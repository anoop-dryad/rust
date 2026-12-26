use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

#[sqlx::test]
pub async fn create_reading_returns_200(pool: PgPool) {
    let app = telemetry_api::app(pool);

    let sensor = json!({"eui": "70b3d57ed0001234", "serial_id": "SN-1"});
    let (status, created_sensor) = send(&app, "POST", "/sensors", Some(sensor)).await;
    assert_eq!(status, StatusCode::CREATED);

    let reading = json!({"value":10});
    let id = created_sensor["id"].as_i64().unwrap();
    let uri = format!("/sensors/{id}/readings");
    let (status, _) = send(&app, "POST", &uri, Some(reading)).await;
    assert_eq!(status, StatusCode::CREATED);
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
