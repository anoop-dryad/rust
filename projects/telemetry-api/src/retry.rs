use std::fmt::Display;
use std::time::Duration;

/// Run `op` up to `attempts` times, sleeping 1, 2, 4, 8 s… between failures.
pub async fn with_retries<T, E: Display>(
    what: &str,
    attempts: u32,
    mut op: impl AsyncFnMut() -> Result<T, E>,
) -> Result<T, E> {
    let mut delay = Duration::from_secs(1);
    let mut attempt = 1;
    loop {
        match op().await {
            Ok(value) => return Ok(value),
            Err(e) if attempt == attempts => return Err(e),
            Err(e) => {
                tracing::warn!(attempt, error = %e, "{what} failed, retrying in {delay:?}");
                tokio::time::sleep(delay).await;
                delay *= 2;
                attempt += 1;
            }
        }
    }
}
