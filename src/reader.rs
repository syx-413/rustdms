use crate::channel::{Channel, Group};
use crate::constants::*;
use crate::data_type::{DataType, PropertyValue, TdmsDataType, TdmsTimeStamp};
use crate::error::{Result, TdmsError};
use crate::file::TdmsFile;
use crate::metadata::{ObjectMetadata, ObjectPath, RawDataIndex, SegmentMetadata};
use crate::segment::{RawData, Segment, SegmentHeader, ToC};
use byteorder::{LittleEndian, ReadBytesExt};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

pub struct TdmsReader<R: Read + Seek> {
    reader: R,
    current_position: u64,
    cumulative_indices: HashMap<ObjectPath, RawDataIndex>,
}

impl<R: Read + Seek> TdmsReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            current_position: 0,
            cumulative_indices: HashMap::new(),
        }
    }

    /// 读取 TDMS 文件
    pub fn read(&mut self) -> Result<TdmsFile> {
        let mut segments = Vec::new();
        let mut segment_count = 0;

        loop {
            let segment_start = self.current_position;
            // eprintln!("Reading segment {} at offset {}", segment_count, segment_start);

            // 读取 segment
            match self.read_segment() {
                Ok(segment) => {
                    segment_count += 1;
                    /*
                    eprintln!("  Segment header: TOC={:?}, NextOffset={}, MetaDataLength={}", 
                       segment.header.toc, segment.header.next_segment_offset, segment.header.meta_data_length);
                    */

                    segments.push(segment.clone());

                    // 检查是否还有下一个 segment
                    if segment.header.next_segment_offset == u64::MAX
                        || segment.header.next_segment_offset == 0
                    {
                        // eprintln!("  Last segment reached (NextOffset={})", segment.header.next_segment_offset);
                        break;
                    }

                    // 移动到下一个 segment
                    self.current_position = segment_start + segment.header.next_segment_offset + 28;
                    // eprintln!("  Seeking to next segment at {}", self.current_position);
                    self.reader.seek(SeekFrom::Start(self.current_position))?;
                }
                Err(TdmsError::Io(ref e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    // 到达文件末尾
                    // eprintln!("  Unexpected EOF at {}", self.current_position);
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        
        // eprintln!("Total segments found: {}", segments.len());

        // 处理所有 segments，构建文件结构
        let file = self.build_file_structure(segments)?;

        Ok(file)
    }

    /// 读取单个 segment
    fn read_segment(&mut self) -> Result<Segment> {
        let segment_start = self.current_position;
        // 读取 segment header
        let header = self.read_segment_header()?;

        let mut segment = Segment::new(header.clone());

        // 读取 metadata（如果存在）
        if header.toc.has_metadata {
            let metadata = self.read_metadata()?;
            segment.metadata = Some(metadata);
        } else {
            // 如果没有 metadata，根据规范，如果 raw data 存在，它使用上一个 segment 的 metadata
            // 这里我们已经在 cumulative_indices 中维护了索引，
            // 但是 Segment 结构可能需要 metadata 来知道在这个 segment 中哪些通道有数据。
            // TDMS 规范：如果没有 metadata，raw data 结构与上一个 segment 相同。
        }

        // 确保位置正确（跳过 metadata）
        self.current_position = segment_start + 28 + header.meta_data_length;
        self.reader.seek(SeekFrom::Start(self.current_position))?;

        // 读取 raw data（如果存在）
        if header.toc.has_raw_data {
            let raw_data_start = self.current_position;
            
            let length = if header.next_segment_offset == u64::MAX {
                let current = self.reader.stream_position()?;
                let end = self.reader.seek(SeekFrom::End(0))?;
                self.reader.seek(SeekFrom::Start(current))?;
                end - current
            } else {
                header.next_segment_offset - header.meta_data_length
            };

            let raw_data = RawData {
                offset: raw_data_start,
                length,
            };
            segment.raw_data = Some(raw_data);
        }

        Ok(segment)
    }

    /// 读取 segment header (LeadIn)
    fn read_segment_header(&mut self) -> Result<SegmentHeader> {
        // 读取 TDSm 标识
        let mut tag = [0u8; 4];
        self.reader.read_exact(&mut tag)?;

        if &tag != TDMS_TAG {
            return Err(TdmsError::InvalidHeader(tag));
        }

        // 读取 ToC
        let toc_bits = self.reader.read_u32::<LittleEndian>()?;
        let toc = ToC::from_bits(toc_bits);

        // 读取版本
        let version = self.reader.read_u32::<LittleEndian>()?;

        // 读取偏移量
        let next_segment_offset = self.reader.read_u64::<LittleEndian>()?;
        let meta_data_length = self.reader.read_u64::<LittleEndian>()?;

        self.current_position += 28; // 4 + 4 + 4 + 8 + 8

        Ok(SegmentHeader {
            toc,
            version,
            next_segment_offset,
            meta_data_length,
        })
    }

    /// 读取 metadata
    fn read_metadata(&mut self) -> Result<SegmentMetadata> {
        let mut metadata = SegmentMetadata::new();

        // 读取对象数量
        let num_objects = self.reader.read_u32::<LittleEndian>()?;
        self.current_position += 4;
        
        // eprintln!("    Metadata objects: {}", num_objects);

        for _ in 0..num_objects {
            // 读取对象路径
            let path = self.read_string()?;
            let object_path = ObjectPath::new(path);
            // eprintln!("    Object: {}", object_path.as_str());

            // 读取 raw data index
            let raw_data_index = self.read_u32()?;

            // 处理 Raw Data Index
            if raw_data_index == 0xFFFFFFFF {
                // 无原始数据
                // eprintln!("      No Raw Data");
                // 从 cumulative_indices 中移除，表示此对象在当前和后续 segment 无数据，直到再次定义
                self.cumulative_indices.remove(&object_path);
            } else if raw_data_index == 0x00000000 {
                // 与上一个 Segment 相同
                // eprintln!("      Index: Same as previous");
                if let Some(index) = self.cumulative_indices.get(&object_path) {
                    metadata.raw_data_indices.insert(object_path.clone(), index.clone());
                    // eprintln!("      Copied index: type={:?}, count={}", index.data_type, index.number_of_values);
                } else {
                    // eprintln!("      WARNING: Previous index not found for reuse for object: {}", object_path.as_str());
                }
            } else {
                // 新的原始数据索引
                // raw_data_index 是索引块的长度
                
                // 数据类型
                let data_type_code = self.read_u32()?;
                let data_type = TdmsDataType::from_u32(data_type_code)?;

                // 数组维数
                let array_dimension = self.read_u32()?;

                // 值数量
                let number_of_values = self.read_u64()?;
                
                // eprintln!("      New Index: type={:?}, count={}", data_type, number_of_values);

                // 如果是变长类型（如字符串），还有总大小
                if data_type == TdmsDataType::String {
                     let _total_size_bytes = self.read_u64()?;
                }

                // 记录索引信息
                if object_path.is_channel() {
                     let raw_index = RawDataIndex {
                        data_type,
                        array_dimension,
                        number_of_values,
                    };
                    metadata.raw_data_indices.insert(object_path.clone(), raw_index.clone());
                    self.cumulative_indices.insert(object_path.clone(), raw_index);
                }
            }

            // 读取属性数量
            let num_properties = self.read_u32()?;
            // eprintln!("      Properties: {}", num_properties);

            let mut obj_metadata = ObjectMetadata::new(object_path.clone());

            // 读取属性
            for _ in 0..num_properties {
                let prop_name = self.read_string()?;
                let prop_value = self.read_property_value()?;
                obj_metadata.add_property(prop_name, prop_value);
            }

            metadata.objects.push(obj_metadata);
        }

        Ok(metadata)
    }

    /// 读取属性值
    fn read_property_value(&mut self) -> Result<PropertyValue> {
        let data_type_code = self.read_u32()?;
        let data_type = TdmsDataType::from_u32(data_type_code)?;

        match data_type {
            TdmsDataType::Void => Ok(PropertyValue::Void),
            TdmsDataType::I8 => Ok(PropertyValue::I8(self.reader.read_i8()?)),
            TdmsDataType::I16 => Ok(PropertyValue::I16(self.reader.read_i16::<LittleEndian>()?)),
            TdmsDataType::I32 => Ok(PropertyValue::I32(self.reader.read_i32::<LittleEndian>()?)),
            TdmsDataType::I64 => Ok(PropertyValue::I64(self.reader.read_i64::<LittleEndian>()?)),
            TdmsDataType::U8 => Ok(PropertyValue::U8(self.reader.read_u8()?)),
            TdmsDataType::U16 => Ok(PropertyValue::U16(self.reader.read_u16::<LittleEndian>()?)),
            TdmsDataType::U32 => Ok(PropertyValue::U32(self.reader.read_u32::<LittleEndian>()?)),
            TdmsDataType::U64 => Ok(PropertyValue::U64(self.reader.read_u64::<LittleEndian>()?)),
            TdmsDataType::SingleFloat => {
                Ok(PropertyValue::F32(self.reader.read_f32::<LittleEndian>()?))
            }
            TdmsDataType::DoubleFloat => {
                Ok(PropertyValue::F64(self.reader.read_f64::<LittleEndian>()?))
            }
            TdmsDataType::String => {
                let s = self.read_string()?;
                Ok(PropertyValue::String(s))
            }
            TdmsDataType::Boolean => Ok(PropertyValue::Boolean(self.reader.read_u8()? != 0)),
            TdmsDataType::TimeStamp => {
                let fraction = self.reader.read_u64::<LittleEndian>()?;
                let seconds = self.reader.read_i64::<LittleEndian>()?;
                self.current_position += 16;
                Ok(PropertyValue::TimeStamp(TdmsTimeStamp::new(
                    seconds, fraction,
                )))
            }
            _ => Err(TdmsError::UnsupportedDataType(data_type_code)),
        }
    }

    /// 读取 UTF-8 字符串
    fn read_string(&mut self) -> Result<String> {
        let length = self.reader.read_u32::<LittleEndian>()? as usize;
        self.current_position += 4;

        let mut buffer = vec![0u8; length];
        self.reader.read_exact(&mut buffer)?;
        self.current_position += length as u64;

        String::from_utf8(buffer).map_err(|e| e.into())
    }

    /// 读取 u32
    fn read_u32(&mut self) -> Result<u32> {
        let value = self.reader.read_u32::<LittleEndian>()?;
        self.current_position += 4;
        Ok(value)
    }

    /// 读取 u64
    fn read_u64(&mut self) -> Result<u64> {
        let value = self.reader.read_u64::<LittleEndian>()?;
        self.current_position += 8;
        Ok(value)
    }

    /// 从 segments 构建文件结构
    fn build_file_structure(&mut self, segments: Vec<Segment>) -> Result<TdmsFile> {
        let mut file = TdmsFile::new("");
        let mut groups_map: HashMap<String, Group> = HashMap::new();
        
        // 维护活动通道列表（顺序很重要）和它们的索引
        let mut active_channels: Vec<ObjectPath> = Vec::new();
        let mut active_indices: HashMap<ObjectPath, RawDataIndex> = HashMap::new();

        for segment in segments {
            // 1. 更新元数据和活动通道状态
            if let Some(metadata) = &segment.metadata {
                // 如果 has_new_obj_list 为 true，则列表被完全替换
                if segment.header.toc.has_new_obj_list {
                    active_channels.clear();
                    // 注意：根据规范，has_new_obj_list 时旧的对象索引通常会失效，除非在由新列表重新定义的 metadata 中再次包含
                    // 但这里为了安全，我们还是先清理，依懒后续的 logic 重新填充
                    active_indices.clear(); 
                }

                // 处理元数据并更新 active_channels
                for obj in &metadata.objects {
                    let path = &obj.path;
                    
                    // 维护顺序：如果不在列表中，且是追加模式，则添加
                    if !active_channels.contains(path) {
                        active_channels.push(path.clone());
                    }

                    if path.is_root() {
                        // 文件级属性
                        for (name, value) in &obj.properties {
                            file.add_property(name.clone(), value.clone());
                        }
                    } else if path.is_group() {
                        // 组级属性
                        let group_name = self.extract_group_name(path.as_str())?;
                        let group = groups_map
                            .entry(group_name.clone())
                            .or_insert_with(|| Group::new(group_name));

                        for (name, value) in &obj.properties {
                            group.add_property(name.clone(), value.clone());
                        }
                    } else if path.is_channel() {
                        // 通道级属性
                        let (group_name, channel_name) =
                            self.extract_channel_path(path.as_str())?;

                        let group = groups_map
                            .entry(group_name.clone())
                            .or_insert_with(|| Group::new(group_name.clone()));

                        let channel = group
                            .channels
                            .entry(channel_name.clone())
                            .or_insert_with(|| Channel::new(group_name.clone(), channel_name));

                        for (name, value) in &obj.properties {
                            channel.add_property(name.clone(), value.clone());
                        }
                        
                        // 更新索引信息
                        if let Some(index) = metadata.raw_data_indices.get(path) {
                            active_indices.insert(path.clone(), index.clone());
                        } else {
                            // 如果对象在 objects 列表中但没有索引，说明它在这个 segment 不包含数据
                            active_indices.remove(path);
                        }
                    }
                }
            }

            // 2. 记录 Raw Data 索引信息 (不再读取数据到内存)
            if let Some(raw_data) = &segment.raw_data {
                let mut current_raw_offset = raw_data.offset;
                
                // 按照 active_channels 的顺序记录数据位置
                for path in &active_channels {
                    if let Some(index) = active_indices.get(path)
                        && path.is_channel() {
                            let (group_name, channel_name) =
                                self.extract_channel_path(path.as_str())?;
                            
                            let group = groups_map
                                .entry(group_name.clone())
                                .or_insert_with(|| Group::new(group_name.clone()));

                            let channel = group
                                .channels
                                .entry(channel_name.clone())
                                .or_insert_with(|| Channel::new(group_name.clone(), channel_name));

                            // 记录数据块信息
                            channel.add_chunk(crate::channel::DataChunk {
                                offset: current_raw_offset,
                                number_of_values: index.number_of_values,
                                data_type: index.data_type,
                            });

                            // 计算下一个通道的偏移量
                            // 注意：如果是变长类型（如字符串），这里逻辑会更复杂，目前主要支持固定长度类型
                            if let Some(type_size) = index.data_type.size() {
                                current_raw_offset += type_size as u64 * index.number_of_values;
                            } else if index.data_type == TdmsDataType::String {
                                // 字符串类型在元数据中没有直接给出总字节数，但在 Segment 级别可能有信息
                                // 或者我们需要在读取 metadata 时把 total_size_bytes 存下来
                                // 简化处理：目前假设索引中记录了总大小
                                // 实际上，TdmsReader::read_metadata 中已经读过了 total_size_bytes
                                // 我们需要把这个信息传递过来
                                // TODO: 完善变长数据类型的偏移计算
                            }
                        }
                }
            }
        }

        // 将所有组添加到文件
        for (_, group) in groups_map {
            file.add_group(group);
        }

        Ok(file)
    }

    /// 读取原始数据值（不 Seek，直接从当前位置读取）
    fn read_raw_data_value(&mut self, index: &RawDataIndex) -> Result<DataType> {
        let count = index.number_of_values as usize;

        let data = match index.data_type {
            TdmsDataType::I8 => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    vec.push(self.reader.read_i8()?);
                }
                DataType::I8(vec)
            }
            TdmsDataType::I16 => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    vec.push(self.reader.read_i16::<LittleEndian>()?);
                }
                DataType::I16(vec)
            }
            TdmsDataType::I32 => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    vec.push(self.reader.read_i32::<LittleEndian>()?);
                }
                DataType::I32(vec)
            }
            TdmsDataType::I64 => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    vec.push(self.reader.read_i64::<LittleEndian>()?);
                }
                DataType::I64(vec)
            }
            TdmsDataType::U8 => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    vec.push(self.reader.read_u8()?);
                }
                DataType::U8(vec)
            }
            TdmsDataType::U16 => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    vec.push(self.reader.read_u16::<LittleEndian>()?);
                }
                DataType::U16(vec)
            }
            TdmsDataType::U32 => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    vec.push(self.reader.read_u32::<LittleEndian>()?);
                }
                DataType::U32(vec)
            }
            TdmsDataType::U64 => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    vec.push(self.reader.read_u64::<LittleEndian>()?);
                }
                DataType::U64(vec)
            }
            TdmsDataType::SingleFloat => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    vec.push(self.reader.read_f32::<LittleEndian>()?);
                }
                DataType::F32(vec)
            }
            TdmsDataType::DoubleFloat => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    vec.push(self.reader.read_f64::<LittleEndian>()?);
                }
                DataType::F64(vec)
            }
            TdmsDataType::String => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    let length = self.reader.read_u32::<LittleEndian>()? as usize;
                    let mut buffer = vec![0u8; length];
                    self.reader.read_exact(&mut buffer)?;
                    vec.push(String::from_utf8(buffer)?);
                }
                DataType::String(vec)
            }
            TdmsDataType::Boolean => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    vec.push(self.reader.read_u8()? != 0);
                }
                DataType::Boolean(vec)
            }
            TdmsDataType::TimeStamp => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    let fraction = self.reader.read_u64::<LittleEndian>()?;
                    let seconds = self.reader.read_i64::<LittleEndian>()?;
                    let ts = TdmsTimeStamp::new(seconds, fraction);
                    vec.push(ts.to_datetime());
                }
                DataType::TimeStamp(vec)
            }
            TdmsDataType::ComplexSingleFloat => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    let real = self.reader.read_f32::<LittleEndian>()?;
                    let imag = self.reader.read_f32::<LittleEndian>()?;
                    vec.push((real, imag));
                }
                DataType::ComplexF32(vec)
            }
            TdmsDataType::ComplexDoubleFloat => {
                let mut vec = Vec::with_capacity(count);
                for _ in 0..count {
                    let real = self.reader.read_f64::<LittleEndian>()?;
                    let imag = self.reader.read_f64::<LittleEndian>()?;
                    vec.push((real, imag));
                }
                DataType::ComplexF64(vec)
            }
            _ => return Err(TdmsError::UnsupportedDataType(index.data_type as u32)),
        };

        Ok(data)
    }

    /// 合并数据（用于跨 segment 的通道数据）
    fn merge_data(&self, existing: &DataType, new: DataType) -> DataType {
        match (existing, new) {
            (DataType::Void, new) => new,
            (DataType::I8(v1), DataType::I8(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::I8(merged)
            }
            (DataType::I16(v1), DataType::I16(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::I16(merged)
            }
            (DataType::I32(v1), DataType::I32(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::I32(merged)
            }
            (DataType::I64(v1), DataType::I64(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::I64(merged)
            }
            (DataType::U8(v1), DataType::U8(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::U8(merged)
            }
            (DataType::U16(v1), DataType::U16(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::U16(merged)
            }
            (DataType::U32(v1), DataType::U32(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::U32(merged)
            }
            (DataType::U64(v1), DataType::U64(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::U64(merged)
            }
            (DataType::F32(v1), DataType::F32(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::F32(merged)
            }
            (DataType::F64(v1), DataType::F64(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::F64(merged)
            }
            (DataType::String(v1), DataType::String(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::String(merged)
            }
            (DataType::Boolean(v1), DataType::Boolean(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::Boolean(merged)
            }
            (DataType::TimeStamp(v1), DataType::TimeStamp(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::TimeStamp(merged)
            }
            (DataType::ComplexF32(v1), DataType::ComplexF32(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::ComplexF32(merged)
            }
            (DataType::ComplexF64(v1), DataType::ComplexF64(v2)) => {
                let mut merged = v1.clone();
                merged.extend(v2);
                DataType::ComplexF64(merged)
            }
            _ => existing.clone(), // 类型不匹配，保持原有数据
        }
    }

    /// 从路径提取组名
    fn extract_group_name(&self, path: &str) -> Result<String> {
        // 路径格式: /'GroupName'
        let path = path.trim_start_matches('/');
        let path = path.trim_matches('\'');
        Ok(path.to_string())
    }

    /// 从路径提取组名和通道名
    fn extract_channel_path(&self, path: &str) -> Result<(String, String)> {
        // 路径格式: /'GroupName'/'ChannelName'
        let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();

        if parts.len() != 2 {
            return Err(TdmsError::InvalidFormat);
        }

        let group_name = parts[0].trim_matches('\'').to_string();
        let channel_name = parts[1].trim_matches('\'').to_string();

        Ok((group_name, channel_name))
    }
}

impl TdmsReader<BufReader<File>> {
    /// 从文件路径读取 TDMS 文件
    pub fn read_file(path: impl AsRef<Path>) -> Result<TdmsFile> {
        let file = File::open(&path)?;
        let reader = BufReader::new(file);
        let mut tdms_reader = TdmsReader::new(reader);
        let mut tdms_file = tdms_reader.read()?;
        tdms_file.path = path.as_ref().to_path_buf();
        Ok(tdms_file)
    }
}
