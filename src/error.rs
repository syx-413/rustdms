use thiserror::Error;

#[derive(Error, Debug)]
pub enum TdmsError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("UTF-8 conversion error: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),

    #[error("Invalid TDMS file format")]
    InvalidFormat,

    #[error("Invalid file header, expected 'TDSm', got: {0:?}")]
    InvalidHeader([u8; 4]),

    #[error("Unsupported data type: 0x{0:X}")]
    UnsupportedDataType(u32),

    #[error("Unsupported TDMS version: {0}")]
    UnsupportedVersion(u32),

    #[error("Channel not found: group={0}, channel={1}")]
    ChannelNotFound(String, String),

    #[error("Group not found: {0}")]
    GroupNotFound(String),

    #[error("Invalid segment offset")]
    InvalidSegmentOffset,

    #[error("Metadata parsing error: {0}")]
    MetadataError(String),
}

pub type Result<T> = std::result::Result<T, TdmsError>;
