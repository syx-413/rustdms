use crate::metadata::SegmentMetadata;

/// ToC (Table of Contents) 标志
#[derive(Debug, Clone, Copy)]
pub struct ToC {
    pub has_metadata: bool,
    pub has_new_obj_list: bool,
    pub has_raw_data: bool,
    pub is_interleaved: bool,
    pub is_big_endian: bool,
    pub has_daqmx_raw_data: bool,
}

impl ToC {
    pub fn from_bits(bits: u32) -> Self {
        use crate::constants::*;
        Self {
            has_metadata: (bits & TOC_META_DATA) != 0,
            has_new_obj_list: (bits & TOC_NEW_OBJ_LIST) != 0,
            has_raw_data: (bits & TOC_RAW_DATA) != 0,
            is_interleaved: (bits & TOC_INTERLEAVED) != 0,
            is_big_endian: (bits & TOC_BIG_ENDIAN) != 0,
            has_daqmx_raw_data: (bits & TOC_DAQ_MX_RAW_DATA) != 0,
        }
    }

    pub fn to_bits(&self) -> u32 {
        use crate::constants::*;
        let mut bits = 0u32;
        if self.has_metadata {
            bits |= TOC_META_DATA;
        }
        if self.has_new_obj_list {
            bits |= TOC_NEW_OBJ_LIST;
        }
        if self.has_raw_data {
            bits |= TOC_RAW_DATA;
        }
        if self.is_interleaved {
            bits |= TOC_INTERLEAVED;
        }
        if self.is_big_endian {
            bits |= TOC_BIG_ENDIAN;
        }
        if self.has_daqmx_raw_data {
            bits |= TOC_DAQ_MX_RAW_DATA;
        }
        bits
    }
}

/// Segment 头部
#[derive(Debug, Clone)]
pub struct SegmentHeader {
    pub toc: ToC,
    pub version: u32,
    pub next_segment_offset: u64,
    pub meta_data_length: u64,
}

/// 原始数据
#[derive(Debug, Clone)]
pub struct RawData {
    pub offset: u64,
    pub length: u64,
}

/// TDMS Segment
#[derive(Debug, Clone)]
pub struct Segment {
    pub header: SegmentHeader,
    pub metadata: Option<SegmentMetadata>,
    pub raw_data: Option<RawData>,
}

impl Segment {
    pub fn new(header: SegmentHeader) -> Self {
        Self {
            header,
            metadata: None,
            raw_data: None,
        }
    }
}
