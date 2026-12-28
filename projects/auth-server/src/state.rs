use crate::keys::Keys;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub keys: Arc<Keys>,
    pub issuer: Arc<str>,
}
