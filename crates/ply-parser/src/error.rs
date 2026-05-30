use thiserror::Error;

pub type Result<T> = std::result::Result<T, ParserError>;

#[derive(Debug, Error)]
pub enum ParserError {
    #[error("Invalid PLY magic number")]
    InvalidMagic,

    #[error("Invalid PLY header: {0}")]
    InvalidHeader(String),

    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),

    #[error("Incomplete data: expected {expected} bytes, got {actual}")]
    IncompleteData { expected: usize, actual: usize },

    #[error("Data alignment error")]
    AlignmentError,

    #[error("Unsupported point stride: expected {expected}, got {actual}")]
    UnsupportedStride { expected: usize, actual: usize },

    #[error("Parse error: {0}")]
    ParseError(String),

    #[error("Compression error: {0}")]
    CompressionError(String),

    #[error("Decompression error: {0}")]
    DecompressionError(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

impl From<nom::Err<nom::error::Error<&[u8]>>> for ParserError {
    fn from(e: nom::Err<nom::error::Error<&[u8]>>) -> Self {
        ParserError::ParseError(e.to_string())
    }
}
