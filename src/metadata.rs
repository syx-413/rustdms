use crate::data_type::PropertyValue;
use std::collections::HashMap;

/// 对象路径（用于标识文件、组、通道）
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ObjectPath(String);

impl ObjectPath {
    pub fn new(path: impl Into<String>) -> Self {
        Self(path.into())
    }

    pub fn root() -> Self {
        Self("/".to_string())
    }

    pub fn group(name: &str) -> Self {
        Self(format!("/'{}'", name))
    }

    pub fn channel(group: &str, channel: &str) -> Self {
        Self(format!("/'{}'/'{}'", group, channel))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_root(&self) -> bool {
        self.0 == "/"
    }

    pub fn is_group(&self) -> bool {
        self.component_count() == 1
    }

    pub fn is_channel(&self) -> bool {
        self.component_count() == 2
    }

    fn component_count(&self) -> usize {
        self.0.split('/').filter(|s| !s.is_empty()).count()
    }
}

impl From<String> for ObjectPath {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for ObjectPath {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

/// 对象元数据
#[derive(Debug, Clone)]
pub struct ObjectMetadata {
    pub path: ObjectPath,
    pub properties: HashMap<String, PropertyValue>,
}

impl ObjectMetadata {
    pub fn new(path: ObjectPath) -> Self {
        Self {
            path,
            properties: HashMap::new(),
        }
    }

    pub fn add_property(&mut self, name: impl Into<String>, value: PropertyValue) {
        self.properties.insert(name.into(), value);
    }

    pub fn get_property(&self, name: &str) -> Option<&PropertyValue> {
        self.properties.get(name)
    }
}

/// 原始数据索引
#[derive(Debug, Clone)]
pub struct RawDataIndex {
    pub data_type: crate::data_type::TdmsDataType,
    pub array_dimension: u32,
    pub number_of_values: u64,
}

/// Segment 元数据
#[derive(Debug, Clone)]
pub struct SegmentMetadata {
    pub objects: Vec<ObjectMetadata>,
    pub raw_data_indices: HashMap<ObjectPath, RawDataIndex>,
}

impl SegmentMetadata {
    pub fn new() -> Self {
        Self {
            objects: Vec::new(),
            raw_data_indices: HashMap::new(),
        }
    }
}

impl Default for SegmentMetadata {
    fn default() -> Self {
        Self::new()
    }
}
