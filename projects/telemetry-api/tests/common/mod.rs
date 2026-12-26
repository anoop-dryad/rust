use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use tower::ServiceExt;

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

pub async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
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
