use axum::{Json, extract::State, http::StatusCode};

use crate::auth::verifier::AuthUser;
use crate::error::AppError;
use crate::models::sensors::{CreatedSensor, NewSensor};
use crate::repo;
use crate::state::AppState;

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(sensor): Json<NewSensor>,
) -> Result<(StatusCode, Json<CreatedSensor>), AppError> {
    user.require_scope("sensors:write")?;
    if !repo::access::site_visible(&state.pool, &user.client_id, sensor.site_id).await? {
        return Err(AppError::NotFound("site not found".into()));
    }
    let new_sensor = repo::sensors::NewSensor {
        eui: sensor.eui,
        serial_id: sensor.serial_id,
        site_id: sensor.site_id,
    };

    let id = repo::sensors::create(&state.pool, &new_sensor).await?;
    Ok((StatusCode::CREATED, Json(CreatedSensor { id })))
}
