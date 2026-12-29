use sqlx::PgPool;

pub struct NewClient {
    pub client_id: String,
    pub secret_hash: String,
    pub scopes: Vec<String>,
    pub audiences: Vec<String>,
}
pub async fn register(pool: &PgPool, client: &NewClient) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO clients (client_id, secret_hash, allowed_scopes, allowed_audiences) VALUES ($1, $2, $3, $4)",
        client.client_id,
        client.secret_hash,
        &client.scopes,
        &client.audiences,
    )
    .execute(pool)
    .await?;
    Ok(())
}
