use sqlx::PgPool;

pub async fn create(pool: &PgPool, eui: &[u8], serial_id: &str) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        "INSERT INTO sensors (eui, serial_id) VALUES ($1, $2) RETURNING id",
        eui,
        serial_id
    )
    .fetch_one(pool)
    .await
}

pub async fn exists(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM sensors WHERE id = $1) AS "exists!""#,
        id
    )
    .fetch_one(pool)
    .await
}
