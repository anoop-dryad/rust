use sqlx::PgPool;
// struct is specific to db results and shoul dnot be moved to models.
pub struct ReadingStats {
    pub total: i64,
    pub avg: Option<f64>,
}

pub struct RawReading {
    pub id: i64,
    pub value: f64,
    pub received_at: jiff_sqlx::Timestamp,
}

pub async fn insert(pool: &PgPool, reading: f64, sensor_id: i64) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        "INSERT INTO readings (value, sensor_id) VALUES ($1, $2)  RETURNING id",
        reading,
        sensor_id
    )
    .fetch_one(pool)
    .await
}

pub async fn stats(pool: &PgPool, sensor_id: i64) -> Result<ReadingStats, sqlx::Error> {
    // alias name 'total!', ! SQLx's macro to treat that column as never NULL, so it generates i64 instead of Option<i64>
    sqlx::query_as!(
        ReadingStats,
        r#"SELECT COUNT(*) as "total!", AVG(value) as avg FROM readings WHERE sensor_id = $1"#,
        sensor_id
    )
    .fetch_one(pool)
    .await
}

pub async fn list(
    pool: &PgPool,
    sensor_id: i64,
    limit: i64,
) -> Result<Vec<RawReading>, sqlx::Error> {
    sqlx::query_as!(
        RawReading,
        r#"SELECT id, value, received_at AS "received_at:jiff_sqlx::Timestamp"
        FROM readings WHERE sensor_id = $1 ORDER BY received_at DESC LIMIT $2"#,
        sensor_id,
        limit
    )
    .fetch_all(pool)
    .await
}
