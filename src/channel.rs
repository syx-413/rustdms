use crate::data_type::{DataType, PropertyValue, TdmsDataType};
use std::collections::HashMap;

/// 数据块索引，记录数据在文件中的位置
#[derive(Debug, Clone)]
pub struct DataChunk {
    pub offset: u64,
    pub number_of_values: u64,
    pub data_type: TdmsDataType,
}

/// TDMS 通道
#[derive(Debug, Clone)]
pub struct Channel {
    pub name: String,
    pub group: String,
    pub properties: HashMap<String, PropertyValue>,
    /// 数据索引块列表（支持跨 Segment 存储）
    pub chunks: Vec<DataChunk>,
    /// 总数据点数
    pub total_samples: u64,
    /// 实际数据（用于写入）
    pub data: Option<DataType>,
}

impl Channel {
    pub fn new(group: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            group: group.into(),
            properties: HashMap::new(),
            chunks: Vec::new(),
            total_samples: 0,
            data: None,
        }
    }

    pub fn with_data(mut self, data: DataType) -> Self {
        self.total_samples = data.len() as u64;
        self.data = Some(data);
        self
    }

    pub fn add_chunk(&mut self, chunk: DataChunk) {
        self.total_samples += chunk.number_of_values;
        self.chunks.push(chunk);
    }

    pub fn add_property(&mut self, name: impl Into<String>, value: PropertyValue) {
        self.properties.insert(name.into(), value);
    }

    pub fn get_property(&self, name: &str) -> Option<&PropertyValue> {
        self.properties.get(name)
    }

    pub fn len(&self) -> usize {
        self.total_samples as usize
    }

    pub fn is_empty(&self) -> bool {
        self.total_samples == 0
    }

    /// 获取完整路径
    pub fn path(&self) -> String {
        format!("/'{}'/'{}'", self.group, self.name)
    }
}

/// TDMS 组
#[derive(Debug, Clone)]
pub struct Group {
    pub name: String,
    pub properties: HashMap<String, PropertyValue>,
    pub channels: HashMap<String, Channel>,
}

impl Group {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            properties: HashMap::new(),
            channels: HashMap::new(),
        }
    }

    pub fn add_channel(&mut self, channel: Channel) {
        self.channels.insert(channel.name.clone(), channel);
    }

    pub fn get_channel(&self, name: &str) -> Option<&Channel> {
        self.channels.get(name)
    }

    pub fn get_channel_mut(&mut self, name: &str) -> Option<&mut Channel> {
        self.channels.get_mut(name)
    }

    pub fn add_property(&mut self, name: impl Into<String>, value: PropertyValue) {
        self.properties.insert(name.into(), value);
    }

    pub fn path(&self) -> String {
        format!("/'{}'", self.name)
    }
}
