use sqlx::PgPool;
// struct is specific to db results and shoul dnot be moved to models.
pub struct ReadingStats {
    pub total: i64,
    pub avg: Option<f64>,
}

// SQLx row only: jiff_sqlx wrapper needed because sqlx has no jiff feature. Never leaves the repo.
struct RawReading {
    id: i64,
    value: f64,
    received_at: jiff_sqlx::Timestamp,
}

// Public repo output: domain types only.
// The repo never imports models/ or handlers/; handlers map this to the API shape.
pub struct ReadingRecord {
    pub id: i64,
    pub value: f64,
    pub received_at: jiff::Timestamp,
}

#[derive(Default)]
pub struct ReadingFilter {
    pub since: Option<jiff::Timestamp>,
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
    filter: &ReadingFilter,
    limit: i64,
) -> Result<Vec<ReadingRecord>, sqlx::Error> {
    let since = filter.since.map(jiff_sqlx::Timestamp::from);

    let rows = sqlx::query_as!(
        RawReading,
        r#"SELECT id, value, received_at AS "received_at:jiff_sqlx::Timestamp"
        FROM readings 
        WHERE sensor_id = $1 
            AND ($2::timestamptz IS NULL OR received_at >= $2)
        ORDER BY received_at DESC 
        LIMIT $3"#,
        sensor_id,
        since as Option<jiff_sqlx::Timestamp>,
        limit
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| ReadingRecord {
            id: r.id,
            value: r.value,
            received_at: r.received_at.to_jiff(),
        })
        .collect())
}
