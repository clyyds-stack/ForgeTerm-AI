use thiserror::Error;

#[derive(Error, Debug)]
pub enum AiEngineError {
    #[error("Provider error: {0}")]
    Provider(String),
    #[error("Configuration error: {0}")]
    Config(String),
    #[error("API key not configured")]
    ApiKeyMissing,
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("Parse error: {0}")]
    Parse(String),
    #[error("Store error: {0}")]
    Store(String),
    #[error("Timeout")]
    Timeout,
    #[error("Cancelled")]
    Cancelled,
}

pub type AiEngineResult<T> = Result<T, AiEngineError>;
