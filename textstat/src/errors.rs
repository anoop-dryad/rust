#[derive(Debug)]
pub enum AppError {
    Io(std::io::Error),
}

// Display: the human-readable message main will print
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            AppError::Io(e) => write!(f, "I/O error: {e}"),
        }
    }
}

// marks AppError as a "real" error type (ecosystem integration)
impl std::error::Error for AppError {}

// THIS is the key one: lets `?` convert io::Error -> AppError automatically
impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e)
    }
}
