mod errors;
mod stats;
pub use errors::AppError;
pub use stats::TextStats;
use std::fs;

pub fn run(path: &str) -> Result<TextStats, AppError> {
    let contents = fs::read_to_string(path)?;
    Ok(TextStats::analyze(&contents))
}
