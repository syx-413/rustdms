use crate::channel::Channel;
use crate::constants::*;
use crate::data_type::{DataType, PropertyValue, TdmsDataType, TdmsTimeStamp};
use crate::error::Result;
use crate::file::TdmsFile;
use crate::segment::ToC;
use byteorder::{LittleEndian, WriteBytesExt};
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

pub struct TdmsWriter<W: Write + Seek> {
    writer: W,
    current_position: u64,
}

impl<W: Write + Seek> TdmsWriter<W> {
    pub fn new(writer: W) -> Self {
        Self {
            writer,
            current_position: 0,
        }
    }
    
    /// 写入 TDMS 文件
    pub fn write(&mut self, file: &TdmsFile) -> Result<()> {
        // 写入单个 segment（简化版本）
        self.write_segment(file)?;
        Ok(())
    }
    
    /// 写入 segment
    fn write_segment(&mut self, file: &TdmsFile) -> Result<()> {
        let segment_start = self.current_position;
        
        // 准备 ToC
        let toc = ToC {
            has_metadata: true,
            has_new_obj_list: true,
            has_raw_data: true,
            is_interleaved: false,
            is_big_endian: false,
            has_daqmx_raw_data: false,
        };
        
        // 预留空间给 segment header
        self.write_segment_header_placeholder()?;
        let metadata_start = self.current_position;
        
        // 写入 metadata
        self.write_metadata(file)?;
        let raw_data_start = self.current_position;
        
        // 写入 raw data
        self.write_raw_data(file)?;
        let segment_end = self.current_position;
        
        // 计算偏移量
        let next_segment_offset = segment_end - segment_start;
        let raw_data_offset = raw_data_start - metadata_start;
        
        // 回到 segment 开始，写入真正的 header
        self.writer.seek(SeekFrom::Start(segment_start))?;
        self.write_segment_header(&toc, next_segment_offset, raw_data_offset)?;
        
        // 移动到 segment 末尾
        self.writer.seek(SeekFrom::Start(segment_end))?;
        self.current_position = segment_end;
        
        Ok(())
    }
    
    /// 写入 segment header 占位符
    fn write_segment_header_placeholder(&mut self) -> Result<()> {
        // TDSm tag
        self.writer.write_all(TDMS_TAG)?;
        
        // ToC (placeholder)
        self.writer.write_u32::<LittleEndian>(0)?;
        
        // Version
        self.writer.write_u32::<LittleEndian>(TDMS_VERSION_2_0)?;
        
        // Next segment offset (placeholder)
        self.writer.write_u64::<LittleEndian>(0)?;
        
        // Raw data offset (placeholder)
        self.writer.write_u64::<LittleEndian>(0)?;
        
        self.current_position += 28;
        Ok(())
    }
    
    /// 写入真正的 segment header
    fn write_segment_header(
        &mut self,
        toc: &ToC,
        next_segment_offset: u64,
        meta_data_length: u64,
    ) -> Result<()> {
        // TDSm tag
        self.writer.write_all(TDMS_TAG)?;
        
        // ToC
        self.writer.write_u32::<LittleEndian>(toc.to_bits())?;
        
        // Version
        self.writer.write_u32::<LittleEndian>(TDMS_VERSION_2_0)?;
        
        // Next segment offset
        self.writer.write_u64::<LittleEndian>(next_segment_offset)?;
        
        // Meta data length
        self.writer.write_u64::<LittleEndian>(meta_data_length)?;
        
        Ok(())
    }
    
    /// 写入 metadata
    fn write_metadata(&mut self, file: &TdmsFile) -> Result<()> {
        // 计算对象数量
        let mut num_objects = 1; // root
        for group in file.groups() {
            num_objects += 1; // group
            num_objects += group.channels.len(); // channels
        }
        
        // 写入对象数量
        self.writer.write_u32::<LittleEndian>(num_objects as u32)?;
        self.current_position += 4;
        
        // 写入文件级对象
        self.write_object_metadata("/", file.properties())?;
        
        //
//写入组和通道
        for group in file.groups() {
            let group_path = format!("/'{}'", group.name);
            self.write_object_metadata(&group_path, &group.properties)?;
            
            // 写入通道
            for channel in group.channels.values() {
                let channel_path = format!("/'{}'/'{}'", group.name, channel.name);
                self.write_channel_metadata(&channel_path, channel)?;
            }
        }
        
        Ok(())
    }
    
    /// 写入对象元数据
    fn write_object_metadata(
        &mut self,
        path: &str,
        properties: &std::collections::HashMap<String, PropertyValue>,
    ) -> Result<()> {
        // 写入路径
        self.write_string(path)?;
        
        // Raw data index (0x00000000 表示有新的元数据)
        self.writer.write_u32::<LittleEndian>(0x00000000)?;
        self.current_position += 4;
        
        // 写入属性数量
        self.writer.write_u32::<LittleEndian>(properties.len() as u32)?;
        self.current_position += 4;
        
        // 写入属性
        for (name, value) in properties {
            self.write_string(name)?;
            self.write_property_value(value)?;
        }
        
        Ok(())
    }
    
    /// 写入通道元数据
    fn write_channel_metadata(&mut self, path: &str, channel: &Channel) -> Result<()> {
        // 写入路径
        self.write_string(path)?;
        
        // Raw data index (0x00000000 表示有新的元数据)
        self.writer.write_u32::<LittleEndian>(0x00000000)?;
        self.current_position += 4;
        
        // 写入属性数量
        self.writer.write_u32::<LittleEndian>(channel.properties.len() as u32)?;
        self.current_position += 4;
        
        // 写入属性
        for (name, value) in &channel.properties {
            self.write_string(name)?;
            self.write_property_value(value)?;
        }
        
        // 写入 raw data index
        if channel.total_samples > 0 {
            // 0x00000014 表示有 raw data
            self.writer.write_u32::<LittleEndian>(0x00000014)?;
            self.current_position += 4;
            
            // 数据类型 (暂时假设为 F64，实际应从 chunks 获取)
            let data_type = if !channel.chunks.is_empty() {
                channel.chunks[0].data_type
            } else {
                TdmsDataType::DoubleFloat
            };
            self.writer.write_u32::<LittleEndian>(data_type as u32)?;
            self.current_position += 4;
            
            // Array dimension (1 for simple array)
            self.writer.write_u32::<LittleEndian>(1)?;
            self.current_position += 4;
            
            // Number of values
            self.writer.write_u64::<LittleEndian>(channel.total_samples)?;
            self.current_position += 8;
        } else {
            // 0xFFFFFFFF 表示没有 raw data
            self.writer.write_u32::<LittleEndian>(0xFFFFFFFF)?;
            self.current_position += 4;
        }
        
        Ok(())
    }
    
    /// 写入属性值
    fn write_property_value(&mut self, value: &PropertyValue) -> Result<()> {
        match value {
            PropertyValue::Void => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::Void as u32)?;
                self.current_position += 4;
            }
            PropertyValue::I8(v) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::I8 as u32)?;
                self.writer.write_i8(*v)?;
                self.current_position += 5;
            }
            PropertyValue::I16(v) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::I16 as u32)?;
                self.writer.write_i16::<LittleEndian>(*v)?;
                self.current_position += 6;
            }
            PropertyValue::I32(v) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::I32 as u32)?;
                self.writer.write_i32::<LittleEndian>(*v)?;
                self.current_position += 8;
            }
            PropertyValue::I64(v) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::I64 as u32)?;
                self.writer.write_i64::<LittleEndian>(*v)?;
                self.current_position += 12;
            }
            PropertyValue::U8(v) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::U8 as u32)?;
                self.writer.write_u8(*v)?;
                self.current_position += 5;
            }
            PropertyValue::U16(v) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::U16 as u32)?;
                self.writer.write_u16::<LittleEndian>(*v)?;
                self.current_position += 6;
            }
            PropertyValue::U32(v) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::U32 as u32)?;
                self.writer.write_u32::<LittleEndian>(*v)?;
                self.current_position += 8;
            }
            PropertyValue::U64(v) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::U64 as u32)?;
                self.writer.write_u64::<LittleEndian>(*v)?;
                self.current_position += 12;
            }
            PropertyValue::F32(v) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::SingleFloat as u32)?;
                self.writer.write_f32::<LittleEndian>(*v)?;
                self.current_position += 8;
            }
            PropertyValue::F64(v) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::DoubleFloat as u32)?;
                self.writer.write_f64::<LittleEndian>(*v)?;
                self.current_position += 12;
            }
            PropertyValue::String(s) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::String as u32)?;
                self.current_position += 4;
                self.write_string(s)?;
            }
            PropertyValue::Boolean(v) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::Boolean as u32)?;
                self.writer.write_u8(if *v { 1 } else { 0 })?;
                self.current_position += 5;
            }
            PropertyValue::TimeStamp(ts) => {
                self.writer.write_u32::<LittleEndian>(TdmsDataType::TimeStamp as u32)?;
                self.writer.write_u64::<LittleEndian>(ts.fraction)?;
                self.writer.write_i64::<LittleEndian>(ts.seconds)?;
                self.current_position += 20;
            }
        }
        Ok(())
    }
    
    /// 写入 raw data
    fn write_raw_data(&mut self, _file: &TdmsFile) -> Result<()> {
        // TODO: 在 Lazy Loading 架构下，写入需要先从源文件读取数据块，再写入目标文件
        // 暂时留空以通过编译
        Ok(())
    }
    
    /// 写入通道数据
    pub fn write_channel_data(&mut self, data: &DataType) -> Result<()> {
        match data {
            DataType::Void => {}
            DataType::I8(vec) => {
                for v in vec {
                    self.writer.write_i8(*v)?;
                }
                self.current_position += vec.len() as u64;
            }
            DataType::I16(vec) => {
                for v in vec {
                    self.writer.write_i16::<LittleEndian>(*v)?;
                }
                self.current_position += (vec.len() * 2) as u64;
            }
            DataType::I32(vec) => {
                for v in vec {
                    self.writer.write_i32::<LittleEndian>(*v)?;
                }
                self.current_position += (vec.len() * 4) as u64;
            }
            DataType::I64(vec) => {
                for v in vec {
                    self.writer.write_i64::<LittleEndian>(*v)?;
                }
                self.current_position += (vec.len() * 8) as u64;
            }
            DataType::U8(vec) => {
                for v in vec {
                    self.writer.write_u8(*v)?;
                }
                self.current_position += vec.len() as u64;
            }
            DataType::U16(vec) => {
                for v in vec {
                    self.writer.write_u16::<LittleEndian>(*v)?;
                }
                self.current_position += (vec.len() * 2) as u64;
            }
            DataType::U32(vec) => {
                for v in vec {
                    self.writer.write_u32::<LittleEndian>(*v)?;
                }
                self.current_position += (vec.len() * 4) as u64;
            }
            DataType::U64(vec) => {
                for v in vec {
                    self.writer.write_u64::<LittleEndian>(*v)?;
                }
                self.current_position += (vec.len() * 8) as u64;
            }
            DataType::F32(vec) => {
                for v in vec {
                    self.writer.write_f32::<LittleEndian>(*v)?;
                }
                self.current_position += (vec.len() * 4) as u64;
            }
            DataType::F64(vec) => {
                for v in vec {
                    self.writer.write_f64::<LittleEndian>(*v)?;
                }
                self.current_position += (vec.len() * 8) as u64;
            }
            DataType::String(vec) => {
                for s in vec {
                    self.write_string(s)?;
                }
            }
            DataType::Boolean(vec) => {
                for v in vec {
                    self.writer.write_u8(if *v { 1 } else { 0 })?;
                }
                self.current_position += vec.len() as u64;
            }
            DataType::TimeStamp(vec) => {
                for dt in vec {
                    let ts = TdmsTimeStamp::from_datetime(*dt);
                    self.writer.write_u64::<LittleEndian>(ts.fraction)?;
                    self.writer.write_i64::<LittleEndian>(ts.seconds)?;
                }
                self.current_position += (vec.len() * 16) as u64;
            }
            DataType::ComplexF32(vec) => {
                for (real, imag) in vec {
                    self.writer.write_f32::<LittleEndian>(*real)?;
                    self.writer.write_f32::<LittleEndian>(*imag)?;
                }
                self.current_position += (vec.len() * 8) as u64;
            }
            DataType::ComplexF64(vec) => {
                for (real, imag) in vec {
                    self.writer.write_f64::<LittleEndian>(*real)?;
                    self.writer.write_f64::<LittleEndian>(*imag)?;
                }
                self.current_position += (vec.len() * 16) as u64;
            }
        }
        Ok(())
    }
    
    /// 写入 UTF-8 字符串
    fn write_string(&mut self, s: &str) -> Result<()> {
        let bytes = s.as_bytes();
        self.writer.write_u32::<LittleEndian>(bytes.len() as u32)?;
        self.writer.write_all(bytes)?;
        self.current_position += 4 + bytes.len() as u64;
        Ok(())
    }
}

impl TdmsWriter<BufWriter<File>> {
    /// 创建新的 TDMS 文件并写入
    pub fn create_file(path: impl AsRef<Path>, file: &TdmsFile) -> Result<()> {
        let file_handle = File::create(path)?;
        let writer = BufWriter::new(file_handle);
        let mut tdms_writer = TdmsWriter::new(writer);
        tdms_writer.write(file)?;
        tdms_writer.writer.flush()?;
        Ok(())
    }
}