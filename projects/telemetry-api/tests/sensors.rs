mod common;
use sqlx::PgPool;

use axum::http::StatusCode;
use common::{create_sensor, send};
use serde_json::json;

#[sqlx::test]
async fn create_sensor_201(pool: PgPool) {
    let site_id = common::default_site(&pool).await;
    let app = common::test_app(pool);
    let (status, _) = send(
        &app,
        "POST",
        "/sensors",
        Some(json!({"eui": "AABBCCDD12345588", "serial_id": "SN-FW-1", "site_id":site_id})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}

#[sqlx::test]
async fn duplicate_eui_returns_409_conflict(pool: PgPool) {
    let site_id = common::default_site(&pool).await;
    let app = common::test_app(pool);
    create_sensor(&app, site_id, "AABBCCDD12345588", "SN-FW-1").await;
    let (status, _) = send(
        &app,
        "POST",
        "/sensors",
        Some(json!({"eui": "AABBCCDD12345588", "serial_id": "SN-FW-2", "site_id":site_id})),
    )
    .await;

    assert_eq!(status, StatusCode::CONFLICT);
}

#[sqlx::test]
async fn duplicate_serial_returns_409_conflict(pool: PgPool) {
    let site_id = common::default_site(&pool).await;
    let app = common::test_app(pool);
    create_sensor(&app, site_id, "AABBCCDD12345588", "SN-FW-1").await;
    let (status, _) = send(
        &app,
        "POST",
        "/sensors",
        Some(json!({"eui": "AABBCCDD12345588", "serial_id": "SN-FW-1", "site_id":site_id})),
    )
    .await;

    assert_eq!(status, StatusCode::CONFLICT);
}

#[sqlx::test]
async fn invalid_eui_returns_422(pool: PgPool) {
    let site_id = common::default_site(&pool).await;
    let app = common::test_app(pool);
    for eui in [
        "AABBC99878787779797",     // 19 chars: odd length
        "70b3d57ed00012",          // 14 hex chars: 7 bytes, too short
        "zzzzzzzzzzzzzzzz",        // 16 chars, not hex
        "70-b3-d5-7e-d0-00-12-34", // separators (we chose plain hex only)
    ] {
        let (status, _) = send(
            &app,
            "POST",
            "/sensors",
            Some(json!({"eui": eui, "serial_id": "SN-FW-1", "site_id":site_id})),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "eui={eui}");
    }
}
