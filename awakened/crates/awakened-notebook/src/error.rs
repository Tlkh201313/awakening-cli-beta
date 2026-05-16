use thiserror::Error;

#[derive(Error, Debug)]
pub enum NotebookError {
    #[error("File not found: {0}")]
    FileNotFound(String),

    #[error("Failed to parse notebook: {0}")]
    ParseError(String),

    #[error("Invalid cell index: {0}")]
    InvalidCellIndex(usize),

    #[error("Failed to write notebook: {0}")]
    WriteFailed(String),

    #[error("Invalid notebook format: {0}")]
    InvalidNotebookFormat(String),
}
