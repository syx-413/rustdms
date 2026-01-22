use crate::channel::{Channel, Group};
use crate::data_type::{DataType, DataTypeView, PropertyValue, TdmsDataType};
use crate::error::{Result, TdmsError};
use crate::segment::Segment;
use memmap2::Mmap;
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};

/// TDMS 文件
#[derive(Debug)]
pub struct TdmsFile {
    pub(crate) path: PathBuf,
    segments: Vec<Segment>,
    groups: HashMap<String, Group>,
    properties: HashMap<String, PropertyValue>,
}

impl TdmsFile {
    /// 创建新的 TDMS 文件对象
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            segments: Vec::new(),
            groups: HashMap::new(),
            properties: HashMap::new(),
        }
    }

    /// 从文件路径打开 TDMS 文件 (仅读取元数据和索引)
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        crate::reader::TdmsReader::read_file(path)
    }

    /// 读取指定通道的所有数据
    pub fn read_channel_data(&self, channel: &Channel) -> Result<DataType> {
        let file = File::open(&self.path)?;
        let mmap = unsafe { Mmap::map(&file)? };
        Self::read_channel_data_from_mmap(&mmap, channel)
    }

    /// 并行加载多个通道的数据
    /// 
    /// 参数 `channels` 是 (group_name, channel_name) 的列表
    pub fn read_channels_parallel(&self, channels: &[(&str, &str)]) -> Result<Vec<Option<DataType>>> {
        let file = File::open(&self.path)?;
        let mmap = unsafe { Mmap::map(&file)? };

        // 使用 Rayon 并行迭代
        let results: Result<Vec<Option<DataType>>> = channels
            .par_iter()
            .map(|(group_name, channel_name)| {
                match self.channel(group_name, channel_name) {
                    Ok(channel) => {
                        Self::read_channel_data_from_mmap(&mmap, channel).map(Some)
                    }
                    Err(_) => Ok(None), // 通道不存在，返回 None
                }
            })
            .collect();

        results
    }

    /// 内部辅助函数：从 mmap 读取通道数据
    fn read_channel_data_from_mmap(mmap: &Mmap, channel: &Channel) -> Result<DataType> {
        if channel.chunks.is_empty() {
            return Ok(DataType::Void);
        }

        let first_chunk = &channel.chunks[0];
        let data_type = first_chunk.data_type;

        // 快速读取宏：利用内存直接拷贝，适用于小端序系统上的数值类型
        macro_rules! read_numeric_chunks {
            ($t:ty, $variant:ident) => {{
                let mut all_data = Vec::with_capacity(channel.total_samples as usize);
                let size = std::mem::size_of::<$t>();
                for chunk in &channel.chunks {
                    let start = chunk.offset as usize;
                    let end = start + (chunk.number_of_values as usize * size);
                    
                    if end > mmap.len() {
                        return Err(TdmsError::Io(std::io::Error::new(
                            std::io::ErrorKind::UnexpectedEof, 
                            "Chunk out of bounds"
                        )));
                    }

                    let slice = &mmap[start..end];
                    
                    if cfg!(target_endian = "little") {
                        let current_len = all_data.len();
                        all_data.reserve(chunk.number_of_values as usize);
                        unsafe {
                            let dst_ptr = (all_data.as_mut_ptr() as *mut $t).add(current_len) as *mut u8;
                            std::ptr::copy_nonoverlapping(
                                slice.as_ptr(),
                                dst_ptr,
                                chunk.number_of_values as usize * size
                            );
                            all_data.set_len(current_len + chunk.number_of_values as usize);
                        }
                    } else {
                        // 大端序系统需要逐个读取 (简化处理，实际应使用 byteorder)
                        // 注意：这里为了简化，如果非小端，暂不支持快速路径
                         return Err(TdmsError::UnsupportedDataType(data_type as u32));
                    }
                }
                Ok(DataType::$variant(all_data))
            }};
        }

        match data_type {
            TdmsDataType::DoubleFloat => read_numeric_chunks!(f64, F64),
            TdmsDataType::SingleFloat => read_numeric_chunks!(f32, F32),
            TdmsDataType::I8 => read_numeric_chunks!(i8, I8),
            TdmsDataType::I16 => read_numeric_chunks!(i16, I16),
            TdmsDataType::I32 => read_numeric_chunks!(i32, I32),
            TdmsDataType::I64 => read_numeric_chunks!(i64, I64),
            TdmsDataType::U8 => read_numeric_chunks!(u8, U8),
            TdmsDataType::U16 => read_numeric_chunks!(u16, U16),
            TdmsDataType::U32 => read_numeric_chunks!(u32, U32),
            TdmsDataType::U64 => read_numeric_chunks!(u64, U64),
             // 字符串等变长类型处理较为复杂，这里简单处理或暂不支持
             TdmsDataType::String => {
                 // 需要逐个解析字符串
                 Err(TdmsError::UnsupportedDataType(data_type as u32))
             }
            _ => Err(TdmsError::UnsupportedDataType(data_type as u32)),
        }
    }


    /// 获取文件路径
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 获取所有组
    pub fn groups(&self) -> impl Iterator<Item = &Group> {
        self.groups.values()
    }

    /// 获取所有组的名称
    pub fn group_names(&self) -> impl Iterator<Item = &String> {
        self.groups.keys()
    }

    /// 获取指定组
    pub fn group(&self, name: &str) -> Option<&Group> {
        self.groups.get(name)
    }

    /// 获取可变组引用
    pub fn group_mut(&mut self, name: &str) -> Option<&mut Group> {
        self.groups.get_mut(name)
    }

    /// 添加组
    pub fn add_group(&mut self, group: Group) {
        self.groups.insert(group.name.clone(), group);
    }

    /// 获取指定通道
    pub fn channel(&self, group_name: &str, channel_name: &str) -> Result<&Channel> {
        self.groups
            .get(group_name)
            .and_then(|g| g.get_channel(channel_name))
            .ok_or_else(|| {
                TdmsError::ChannelNotFound(group_name.to_string(), channel_name.to_string())
            })
    }

    /// 获取所有通道（扁平化）
    pub fn all_channels(&self) -> impl Iterator<Item = &Channel> {
        self.groups.values().flat_map(|g| g.channels.values())
    }

    /// 添加文件级属性
    pub fn add_property(&mut self, name: impl Into<String>, value: PropertyValue) {
        self.properties.insert(name.into(), value);
    }

    /// 获取文件级属性
    pub fn get_property(&self, name: &str) -> Option<&PropertyValue> {
        self.properties.get(name)
    }

    /// 获取文件的所有属性
    pub fn properties(&self) -> &HashMap<String, PropertyValue> {
        &self.properties
    }

    /// 获取 segment 数量
    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    /// 获取所有 segments
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// 保存到文件
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        crate::writer::TdmsWriter::create_file(path, self)
    }
}

/// 内存映射的 TDMS 文件（支持零拷贝视图）
pub struct MappedTdmsFile {
    file: TdmsFile,
    mmap: Mmap,
}

impl MappedTdmsFile {
    pub fn new(file: TdmsFile) -> Result<Self> {
        let f = File::open(&file.path)?;
        let mmap = unsafe { Mmap::map(&f)? };
        Ok(Self { file, mmap })
    }

    pub fn file(&self) -> &TdmsFile {
        &self.file
    }

    /// 获取指定通道的零拷贝视图
    pub fn read_channel_view(&self, group_name: &str, channel_name: &str) -> Result<DataTypeView<'_>> {
        let channel = self.file.channel(group_name, channel_name)?;
        
        if channel.chunks.is_empty() {
            return Ok(DataTypeView::Void);
        }

        let first_chunk = &channel.chunks[0];
        let data_type = first_chunk.data_type;

        // 验证切片宏
        macro_rules! create_view {
            ($t:ty, $variant:ident) => {{
                let mut slices = Vec::with_capacity(channel.chunks.len());
                let size = std::mem::size_of::<$t>();
                
                for chunk in &channel.chunks {
                    let start = chunk.offset as usize;
                    let end = start + (chunk.number_of_values as usize * size);
                    
                    if end > self.mmap.len() {
                        return Err(TdmsError::Io(std::io::Error::new(
                            std::io::ErrorKind::UnexpectedEof, 
                            "Chunk out of bounds"
                        )));
                    }

                    // 获取字节切片
                    let byte_slice = &self.mmap[start..end];
                    
                    // 转换为对应类型的切片 (unsafe cast)
                    // 注意：这要求数据在内存中是正确对齐的。
                    // TDMS 文件通常是 packed 的，但基本类型通常是对齐的。
                    // 这里的 unsafe cast 需要谨慎，如果不对齐可能会 crash (在某些架构上) 或性能下降。
                    // 对于 x86 它是安全的 (允许非对齐读取)，但对于 ARM 可能有问题。
                    // 更严格的做法是使用 `bytemuck` 或检查对齐。
                    // 这里为了演示零拷贝，假设对齐或 x86 环境。
                    let (_, typed_slice, _) = unsafe { byte_slice.align_to::<$t>() };
                    
                    // 如果 align_to 返回了前缀或后缀，说明不对齐
                    if typed_slice.len() != chunk.number_of_values as usize {
                        // 不对齐，无法直接零拷贝为 &[T]
                        // 在这种情况下，我们可能需要 fallback 到 copy 或者报错。
                        // 为了严谨，这里报错或回退。
                        return Err(TdmsError::Io(std::io::Error::new(
                            std::io::ErrorKind::InvalidData, 
                            "Data alignment mismatch for zero-copy"
                        )));
                    }
                    
                    slices.push(typed_slice);
                }
                Ok(DataTypeView::$variant(slices))
            }};
        }

        if !cfg!(target_endian = "little") {
             return Err(TdmsError::UnsupportedDataType(data_type as u32));
        }

        match data_type {
            TdmsDataType::DoubleFloat => create_view!(f64, F64),
            TdmsDataType::SingleFloat => create_view!(f32, F32),
            TdmsDataType::I8 => create_view!(i8, I8),
            TdmsDataType::I16 => create_view!(i16, I16),
            TdmsDataType::I32 => create_view!(i32, I32),
            TdmsDataType::I64 => create_view!(i64, I64),
            TdmsDataType::U8 => create_view!(u8, U8),
            TdmsDataType::U16 => create_view!(u16, U16),
            TdmsDataType::U32 => create_view!(u32, U32),
            TdmsDataType::U64 => create_view!(u64, U64),
            _ => Err(TdmsError::UnsupportedDataType(data_type as u32)),
        }
    }
}
