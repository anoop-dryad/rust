use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct Stats {
    pub total_readings: usize,
    pub average: f64,
}

#[derive(Deserialize)]
pub struct NewReading {
    pub value: f64,
}
