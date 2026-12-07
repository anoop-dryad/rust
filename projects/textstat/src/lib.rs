mod errors;
mod stats;
pub use errors::AppError;
pub use stats::TextStats;
use std::path::PathBuf;
use std::sync::mpsc;
use std::{fs, thread};

pub fn run(path: &str) -> Result<TextStats, AppError> {
    let contents = fs::read_to_string(path)?;
    Ok(TextStats::analyze(&contents))
}

pub fn run_dir(path: &str) -> Result<Vec<(PathBuf, TextStats)>, AppError> {
    let files = get_files(path)?;
    let (tx, rx) = mpsc::channel();
    for file in files {
        let cloned_tx = tx.clone();
        thread::spawn(move || match fs::read_to_string(&file) {
            Ok(content) => {
                cloned_tx
                    .send((file, TextStats::analyze(&content)))
                    .unwrap();
            }
            Err(e) => {
                eprintln!("file content read error : {e}");
            }
        });
    }
    drop(tx);
    let mut results: Vec<(PathBuf, TextStats)> = rx.into_iter().collect();
    results.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    Ok(results)
}

fn get_files(folder_path: &str) -> Result<Vec<PathBuf>, AppError> {
    let paths = fs::read_dir(folder_path)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();

    Ok(paths)
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn test_get_files() {
        assert_eq!(
            get_files("./src").is_ok_and(|entry| !entry.is_empty()),
            true
        );
    }
}
