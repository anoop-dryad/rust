use sqlx::PgPool;

use crate::keys::Keys;
use std::sync::Arc;

#[allow(dead_code)]
#[derive(Clone)]
pub struct AppState {
    pub keys: Arc<Keys>,
    pub issuer: Arc<str>,
    pub pool: PgPool,
}
