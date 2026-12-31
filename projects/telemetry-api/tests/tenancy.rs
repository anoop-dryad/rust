mod common;

use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
    response::Response,
};
use serde_json::json;
use sqlx::PgPool;
use tower::ServiceExt;

/// Sensor and site ids of the test tree. The token's client (TEST_CLIENT) is assigned to `acme`.
struct Tree {
    hq: i64,
    acme: i64,
    north: i64,
    other: i64,
    other_site: i64,
}

async fn insert_sensor(pool: &PgPool, site_id: i64, n: u8) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO sensors (eui, serial_id, site_id) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(vec![n; 8]) // 8 bytes, as the EUI CHECK requires
    .bind(format!("tenancy-{n}"))
    .bind(site_id)
    .fetch_one(pool)
    .await
    .expect("insert sensor")
}

async fn build_tree(pool: &PgPool) -> Tree {
    let root = common::insert_org(pool, None, "root").await;
    let acme = common::insert_org(pool, Some(root), "acme").await;
    let north = common::insert_org(pool, Some(acme), "acme-north").await;
    let other = common::insert_org(pool, Some(root), "other").await;

    let hq_site = common::insert_site(pool, root, "hq").await;
    let acme_site = common::insert_site(pool, acme, "acme-site").await;
    let north_site = common::insert_site(pool, north, "north-site").await;
    let other_site = common::insert_site(pool, other, "other-site").await;

    common::assign_client(pool, common::TEST_CLIENT, acme).await;

    Tree {
        hq: insert_sensor(pool, hq_site, 1).await,
        acme: insert_sensor(pool, acme_site, 2).await,
        north: insert_sensor(pool, north_site, 3).await,
        other: insert_sensor(pool, other_site, 4).await,
        other_site,
    }
}

async fn send(
    pool: &PgPool,
    method: Method,
    uri: &str,
    auth: String,
    body: Option<serde_json::Value>,
) -> Response {
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, auth);
    let body = match body {
        Some(json) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    common::test_app(pool.clone())
        .oneshot(req.body(body).unwrap())
        .await
        .unwrap()
}

async fn list_readings(pool: &PgPool, sensor_id: i64) -> Response {
    send(
        pool,
        Method::GET,
        &format!("/sensors/{sensor_id}/readings"),
        common::bearer(),
        None,
    )
    .await
}

// ---------- reading: inheritance flows down only ----------

#[sqlx::test]
async fn sees_sensor_of_own_org(pool: PgPool) {
    let tree = build_tree(&pool).await;
    assert_eq!(
        list_readings(&pool, tree.acme).await.status(),
        StatusCode::OK
    );
}

#[sqlx::test]
async fn sees_sensor_of_descendant_org(pool: PgPool) {
    let tree = build_tree(&pool).await;
    assert_eq!(
        list_readings(&pool, tree.north).await.status(),
        StatusCode::OK
    );
}

#[sqlx::test]
async fn cannot_see_sensor_of_ancestor_org(pool: PgPool) {
    let tree = build_tree(&pool).await;
    assert_eq!(
        list_readings(&pool, tree.hq).await.status(),
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn cannot_see_sensor_of_sibling_org(pool: PgPool) {
    let tree = build_tree(&pool).await;
    assert_eq!(
        list_readings(&pool, tree.other).await.status(),
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn unassigned_client_sees_nothing(pool: PgPool) {
    let tree = build_tree(&pool).await;
    let mut claims = common::valid_claims();
    claims["client_id"] = json!("stranger");
    claims["sub"] = json!("stranger");
    let auth = format!("Bearer {}", common::sign(&claims));

    let res = send(
        &pool,
        Method::GET,
        &format!("/sensors/{}/readings", tree.acme),
        auth,
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

// ---------- no enumeration: "not yours" looks exactly like "doesn't exist" ----------

#[sqlx::test]
async fn invisible_sensor_looks_like_missing_sensor(pool: PgPool) {
    let tree = build_tree(&pool).await;

    let invisible = list_readings(&pool, tree.other).await;
    let missing = list_readings(&pool, 999_999).await;

    assert_eq!(invisible.status(), missing.status());
    let invisible_body = to_bytes(invisible.into_body(), usize::MAX).await.unwrap();
    let missing_body = to_bytes(missing.into_body(), usize::MAX).await.unwrap();
    assert_eq!(invisible_body, missing_body);
}

// ---------- writing: no writes into other orgs ----------

#[sqlx::test]
async fn cannot_write_reading_to_other_org(pool: PgPool) {
    let tree = build_tree(&pool).await;
    let uri = format!("/sensors/{}/readings", tree.other);

    let res = send(
        &pool,
        Method::POST,
        &uri,
        common::bearer(),
        Some(json!({ "value": 1.0 })),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM readings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0, "nothing may be written, not just a 404 returned");
}

#[sqlx::test]
async fn cannot_create_sensor_in_other_org_site(pool: PgPool) {
    let tree = build_tree(&pool).await;
    let body =
        json!({ "eui": "aabbccddeeff0011", "serial_id": "intruder", "site_id": tree.other_site });

    let res = send(
        &pool,
        Method::POST,
        "/sensors",
        common::bearer(),
        Some(body),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}
