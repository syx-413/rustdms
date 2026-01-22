//! TDMS (Technical Data Management Streaming) 文件格式的 Rust 实现
//!
//! 支持读取和写入 National Instruments TDMS 文件格式。

mod channel;
mod constants;
mod data_type;
mod error;
mod file;
mod metadata;
mod reader;
mod segment;
mod writer;

// 公开主要类型
pub use channel::{Channel, Group};
pub use data_type::{DataType, DataTypeView, PropertyValue, TdmsDataType, TdmsTimeStamp};
pub use error::{Result, TdmsError};
pub use file::{MappedTdmsFile, TdmsFile};
pub use segment::{Segment, SegmentHeader, ToC};
pub use writer::TdmsWriter;

// 预导入模块
pub mod prelude {
    pub use crate::{
        Channel, DataType, Group, PropertyValue, Result, TdmsDataType, TdmsError, TdmsFile,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_file() {
        let file = TdmsFile::new("test.tdms");
        assert_eq!(file.path().to_str().unwrap(), "test.tdms");
    }

    #[test]
    fn test_create_channel() {
        let channel =
            Channel::new("Group1", "Channel1").with_data(DataType::F64(vec![1.0, 2.0, 3.0]));

        assert_eq!(channel.group, "Group1");
        assert_eq!(channel.name, "Channel1");
        assert_eq!(channel.len(), 3);
    }
}
