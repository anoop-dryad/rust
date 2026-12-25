use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct Stats {
    pub total_readings: i64,
    pub average: Option<f64>,
}

#[derive(Deserialize)]
pub struct NewReading {
    pub value: f64,
}

#[derive(Deserialize)]
pub struct ListParams {
    pub limit: Option<i64>,
    pub since: Option<jiff::Timestamp>,
}

#[derive(Serialize)]
pub struct Reading {
    pub id: i64,
    pub value: f64,
    pub received_at: jiff::Timestamp,
}
