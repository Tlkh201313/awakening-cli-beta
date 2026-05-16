use thiserror::Error;

#[derive(Debug, Error)]
pub enum GitError {
    #[error("Git command failed: {0}")]
    CommandFailed(String),

    #[error("Not a git repository: {0}")]
    NotAGitRepo(String),

    #[error("Dangerous command blocked: {0}")]
    DangerousCommand(String),

    #[error("GitHub CLI (gh) not found: {0}")]
    GhNotFound(String),

    #[error("Failed to parse output: {0}")]
    ParseError(String),
}
