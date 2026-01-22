use crate::error::{Result, TdmsError};
use chrono::{DateTime, Utc};
use std::fmt;

/// TDMS 数据类型枚举
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum TdmsDataType {
    Void = 0x00,
    I8 = 0x01,
    I16 = 0x02,
    I32 = 0x03,
    I64 = 0x04,
    U8 = 0x05,
    U16 = 0x06,
    U32 = 0x07,
    U64 = 0x08,
    SingleFloat = 0x09,
    DoubleFloat = 0x0A,
    ExtendedFloat = 0x0B,
    SingleFloatWithUnit = 0x19,
    DoubleFloatWithUnit = 0x1A,
    ExtendedFloatWithUnit = 0x1B,
    String = 0x20,
    Boolean = 0x21,
    TimeStamp = 0x44,
    FixedPoint = 0x4F,
    ComplexSingleFloat = 0x08000C,
    ComplexDoubleFloat = 0x10000D,
    DAQmxRawData = 0xFFFFFFFF,
}

impl TdmsDataType {
    pub fn from_u32(value: u32) -> Result<Self> {
        match value {
            0x00 => Ok(Self::Void),
            0x01 => Ok(Self::I8),
            0x02 => Ok(Self::I16),
            0x03 => Ok(Self::I32),
            0x04 => Ok(Self::I64),
            0x05 => Ok(Self::U8),
            0x06 => Ok(Self::U16),
            0x07 => Ok(Self::U32),
            0x08 => Ok(Self::U64),
            0x09 => Ok(Self::SingleFloat),
            0x0A => Ok(Self::DoubleFloat),
            0x0B => Ok(Self::ExtendedFloat),
            0x19 => Ok(Self::SingleFloatWithUnit),
            0x1A => Ok(Self::DoubleFloatWithUnit),
            0x1B => Ok(Self::ExtendedFloatWithUnit),
            0x20 => Ok(Self::String),
            0x21 => Ok(Self::Boolean),
            0x44 => Ok(Self::TimeStamp),
            0x4F => Ok(Self::FixedPoint),
            0x08000C => Ok(Self::ComplexSingleFloat),
            0x10000D => Ok(Self::ComplexDoubleFloat),
            0xFFFFFFFF => Ok(Self::DAQmxRawData),
            _ => Err(TdmsError::UnsupportedDataType(value)),
        }
    }

    /// 获取固定大小数据类型的字节大小
    pub fn size(&self) -> Option<usize> {
        match self {
            Self::Void => Some(0),
            Self::I8 | Self::U8 | Self::Boolean => Some(1),
            Self::I16 | Self::U16 => Some(2),
            Self::I32 | Self::U32 | Self::SingleFloat => Some(4),
            Self::I64 | Self::U64 | Self::DoubleFloat => Some(8),
            Self::ExtendedFloat => Some(10),
            Self::TimeStamp => Some(16),
            Self::ComplexSingleFloat => Some(8),
            Self::ComplexDoubleFloat => Some(16),
            Self::FixedPoint => Some(8),
            _ => None, // 变长类型
        }
    }

    pub fn is_variable_length(&self) -> bool {
        self.size().is_none()
    }
}

impl fmt::Display for TdmsDataType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

/// TDMS 时间戳
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TdmsTimeStamp {
    /// 从 1904-01-01 00:00:00 UTC 开始的秒数
    pub seconds: i64,
    /// 分数秒（单位是 2^-64 秒）
    pub fraction: u64,
}

impl TdmsTimeStamp {
    pub fn new(seconds: i64, fraction: u64) -> Self {
        Self { seconds, fraction }
    }

    pub fn to_datetime(&self) -> DateTime<Utc> {
        use crate::constants::TDMS_EPOCH_OFFSET;

        let unix_seconds = self.seconds - TDMS_EPOCH_OFFSET;
        let nanos = ((self.fraction as f64 / u64::MAX as f64) * 1_000_000_000.0) as u32;

        DateTime::from_timestamp(unix_seconds, nanos)
            .unwrap_or_else(|| DateTime::from_timestamp(0, 0).unwrap())
    }

    pub fn from_datetime(dt: DateTime<Utc>) -> Self {
        use crate::constants::TDMS_EPOCH_OFFSET;

        let unix_seconds = dt.timestamp();
        let nanos = dt.timestamp_subsec_nanos();

        let seconds = unix_seconds + TDMS_EPOCH_OFFSET;
        let fraction = ((nanos as f64 / 1_000_000_000.0) * u64::MAX as f64) as u64;

        Self { seconds, fraction }
    }
}

/// 通道数据类型（包含实际数据向量）
#[derive(Debug, Clone)]
pub enum DataType {
    Void,
    I8(Vec<i8>),
    I16(Vec<i16>),
    I32(Vec<i32>),
    I64(Vec<i64>),
    U8(Vec<u8>),
    U16(Vec<u16>),
    U32(Vec<u32>),
    U64(Vec<u64>),
    F32(Vec<f32>),
    F64(Vec<f64>),
    String(Vec<String>),
    Boolean(Vec<bool>),
    TimeStamp(Vec<DateTime<Utc>>),
    ComplexF32(Vec<(f32, f32)>),
    ComplexF64(Vec<(f64, f64)>),
}

impl DataType {
    /// 获取数据长度
    pub fn len(&self) -> usize {
        match self {
            Self::Void => 0,
            Self::I8(v) => v.len(),
            Self::I16(v) => v.len(),
            Self::I32(v) => v.len(),
            Self::I64(v) => v.len(),
            Self::U8(v) => v.len(),
            Self::U16(v) => v.len(),
            Self::U32(v) => v.len(),
            Self::U64(v) => v.len(),
            Self::F32(v) => v.len(),
            Self::F64(v) => v.len(),
            Self::String(v) => v.len(),
            Self::Boolean(v) => v.len(),
            Self::TimeStamp(v) => v.len(),
            Self::ComplexF32(v) => v.len(),
            Self::ComplexF64(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 获取数据类型
    pub fn data_type(&self) -> TdmsDataType {
        match self {
            Self::Void => TdmsDataType::Void,
            Self::I8(_) => TdmsDataType::I8,
            Self::I16(_) => TdmsDataType::I16,
            Self::I32(_) => TdmsDataType::I32,
            Self::I64(_) => TdmsDataType::I64,
            Self::U8(_) => TdmsDataType::U8,
            Self::U16(_) => TdmsDataType::U16,
            Self::U32(_) => TdmsDataType::U32,
            Self::U64(_) => TdmsDataType::U64,
            Self::F32(_) => TdmsDataType::SingleFloat,
            Self::F64(_) => TdmsDataType::DoubleFloat,
            Self::String(_) => TdmsDataType::String,
            Self::Boolean(_) => TdmsDataType::Boolean,
            Self::TimeStamp(_) => TdmsDataType::TimeStamp,
            Self::ComplexF32(_) => TdmsDataType::ComplexSingleFloat,
            Self::ComplexF64(_) => TdmsDataType::ComplexDoubleFloat,
        }
    }
}

/// 零拷贝数据视图（引用内存映射切片）
#[derive(Debug, Clone)]
pub enum DataTypeView<'a> {
    Void,
    I8(Vec<&'a [i8]>),
    I16(Vec<&'a [i16]>),
    I32(Vec<&'a [i32]>),
    I64(Vec<&'a [i64]>),
    U8(Vec<&'a [u8]>),
    U16(Vec<&'a [u16]>),
    U32(Vec<&'a [u32]>),
    U64(Vec<&'a [u64]>),
    F32(Vec<&'a [f32]>),
    F64(Vec<&'a [f64]>),
    // 字符串和布尔值等复杂类型难以直接零拷贝，通常需要解析
    // 这里为了完整性可以保留 owned 版本或者暂时不支持
}

impl<'a> DataTypeView<'a> {
    pub fn data_type(&self) -> TdmsDataType {
        match self {
            Self::Void => TdmsDataType::Void,
            Self::I8(_) => TdmsDataType::I8,
            Self::I16(_) => TdmsDataType::I16,
            Self::I32(_) => TdmsDataType::I32,
            Self::I64(_) => TdmsDataType::I64,
            Self::U8(_) => TdmsDataType::U8,
            Self::U16(_) => TdmsDataType::U16,
            Self::U32(_) => TdmsDataType::U32,
            Self::U64(_) => TdmsDataType::U64,
            Self::F32(_) => TdmsDataType::SingleFloat,
            Self::F64(_) => TdmsDataType::DoubleFloat,
        }
    }
}

/// 属性值（单个值，用于元数据）
#[derive(Debug, Clone)]
pub enum PropertyValue {
    Void,
    I8(i8),
    I16(i16),
    I32(i32),
    I64(i64),
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    F32(f32),
    F64(f64),
    String(String),
    Boolean(bool),
    TimeStamp(TdmsTimeStamp),
}

impl fmt::Display for PropertyValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Void => write!(f, "void"),
            Self::I8(v) => write!(f, "{}", v),
            Self::I16(v) => write!(f, "{}", v),
            Self::I32(v) => write!(f, "{}", v),
            Self::I64(v) => write!(f, "{}", v),
            Self::U8(v) => write!(f, "{}", v),
            Self::U16(v) => write!(f, "{}", v),
            Self::U32(v) => write!(f, "{}", v),
            Self::U64(v) => write!(f, "{}", v),
            Self::F32(v) => write!(f, "{}", v),
            Self::F64(v) => write!(f, "{}", v),
            Self::String(v) => write!(f, "{}", v),
            Self::Boolean(v) => write!(f, "{}", v),
            Self::TimeStamp(v) => write!(f, "{}", v.to_datetime()),
        }
    }
}
