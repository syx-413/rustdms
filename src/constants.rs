/// TDMS 文件头标识
pub const TDMS_TAG: &[u8; 4] = b"TDSm";

/// TDMS 版本
pub const TDMS_VERSION_2_0: u32 = 4712;
#[allow(dead_code)]
pub const TDMS_VERSION_1_0: u32 = 4713;

/// ToC (Table of Contents) 位标志
pub const TOC_META_DATA: u32 = 1 << 1;
pub const TOC_NEW_OBJ_LIST: u32 = 1 << 2;
pub const TOC_RAW_DATA: u32 = 1 << 3;
pub const TOC_INTERLEAVED: u32 = 1 << 5;
pub const TOC_BIG_ENDIAN: u32 = 1 << 6;
pub const TOC_DAQ_MX_RAW_DATA: u32 = 1 << 7;

/// TDMS Epoch (1904-01-01 00:00:00 UTC)
/// 与 Unix Epoch (1970-01-01) 的差值（秒）
pub const TDMS_EPOCH_OFFSET: i64 = 2082844800;
