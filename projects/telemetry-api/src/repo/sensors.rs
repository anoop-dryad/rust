use sqlx::PgPool;

pub struct NewSensor {
    pub eui: [u8; 8],
    pub serial_id: String,
    pub site_id: i64,
}
pub async fn create(pool: &PgPool, sensor: &NewSensor) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        "INSERT INTO sensors (eui, serial_id, site_id) VALUES ($1, $2, $3) RETURNING id",
        &sensor.eui,
        sensor.serial_id,
        sensor.site_id
    )
    .fetch_one(pool)
    .await
}
