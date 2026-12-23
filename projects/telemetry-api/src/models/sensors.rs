use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct NewSensor {
    #[serde(with = "hex")]
    pub eui: [u8; 8],
    pub serial_id: String,
}
#[derive(Serialize)]
pub struct CreatedSensor {
    pub id: i64,
}
