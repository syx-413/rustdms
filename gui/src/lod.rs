use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// 一个 LOD 级别的 Min/Max 对
#[repr(C)]
#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
pub struct MinMaxPair {
    pub min: f32,
    pub max: f32,
}

/// LOD 元数据，存储在 lod/[hash]/meta.json
#[derive(Debug, Serialize, Deserialize)]
pub struct LodMetadata {
    pub original_file: String,
    pub total_points: usize,
    pub channels: Vec<String>,
    pub levels: Vec<usize>, // 例如 [10, 100, 1000, 10000]
}

pub struct LodManager {
    base_dir: PathBuf,
}

impl LodManager {
    pub fn new() -> Self {
        let mut base_dir = std::env::current_dir().unwrap_or_default();
        base_dir.push("lod");
        if !base_dir.exists() {
            let _ = fs::create_dir_all(&base_dir);
        }
        Self { base_dir }
    }

    pub fn get_lod_dir(&self, file_path: &str) -> PathBuf {
        let path = Path::new(file_path);
        let file_name = path.file_name().unwrap_or_default().to_string_lossy();
        // 简单处理：使用文件名作为文件夹名
        // 实际开发中建议使用 Hash 以防重名
        self.base_dir.join(file_name.as_ref())
    }

    pub fn is_lod_available(&self, file_path: &str) -> bool {
        let dir = self.get_lod_dir(file_path);
        dir.exists() && dir.join("meta.json").exists()
    }

    pub fn load_metadata(&self, file_path: &str) -> io::Result<LodMetadata> {
        let meta_path = self.get_lod_dir(file_path).join("meta.json");
        let content = fs::read_to_string(meta_path)?;
        serde_json::from_str(&content).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    pub fn read_lod_segment(
        &self,
        file_path: &str,
        channel: &str,
        level: usize, // 0 为原始数据(暂不持持), 1, 2, 3...
        start_bucket: usize,
        end_bucket: usize,
    ) -> io::Result<Vec<[f64; 2]>> {
        let dir = self.get_lod_dir(file_path);
        let lod_file_path = dir.join(format!("{}.lod", channel));
        let mut file = File::open(lod_file_path)?;
        let meta = self.load_metadata(file_path)?;

        // 计算偏移量
        // 每个 Level 的起始位置需要预先计算并存放在文件头或元数据中
        // 为了简单，我们规定：
        // Level 1: 偏移 0
        // Level 2: 偏移 Level 1 的长度
        // ...

        // 改进：元数据中存储每个 Level 的起始偏移
        // 这里简化：每个通道文件内按顺序存放 Level 1, 2, 3...

        let mut current_offset = 0u64;
        for i in 1..level {
            let points_at_level = meta.total_points.div_ceil(meta.levels[i - 1]);
            current_offset += (points_at_level * std::mem::size_of::<MinMaxPair>()) as u64;
        }

        let bucket_size = std::mem::size_of::<MinMaxPair>() as u64;
        file.seek(SeekFrom::Start(
            current_offset + (start_bucket as u64 * bucket_size),
        ))?;

        let count = end_bucket - start_bucket;
        let mut buffer = vec![0u8; count * bucket_size as usize];
        file.read_exact(&mut buffer)?;

        let pairs: &[MinMaxPair] =
            unsafe { std::slice::from_raw_parts(buffer.as_ptr() as *const MinMaxPair, count) };

        // 将 [min, max] 对转换为 [time, value] 点用于渲染
        // 注意：LOD 通常用于宏观查看，所以我们将 min 和 max 都作为点返回
        let mut points = Vec::with_capacity(count * 2);
        let factor = if level == 0 {
            1.0
        } else {
            meta.levels[level - 1] as f64
        };

        for (i, pair) in pairs.iter().enumerate() {
            let t = (start_bucket + i) as f64 * factor;
            points.push([t, pair.min as f64]);
            points.push([t, pair.max as f64]);
        }

        Ok(points)
    }

    /// 删除所有 LOD 缓存文件
    pub fn cleanup_all(&self) -> io::Result<()> {
        if self.base_dir.exists() {
            fs::remove_dir_all(&self.base_dir)?;
        }
        Ok(())
    }
}

pub struct LodGenerator;

impl LodGenerator {
    pub fn generate<F>(
        original_file: &str,
        data: &HashMap<String, Vec<f64>>,
        manager: &LodManager,
        progress_callback: F,
    ) -> io::Result<LodMetadata>
    where
        F: Fn(f32, &str),
    {
        let dir = manager.get_lod_dir(original_file);
        if !dir.exists() {
            fs::create_dir_all(&dir)?;
        }

        let total_points = data.values().map(|v| v.len()).max().unwrap_or(0);
        let channels: Vec<String> = data.keys().cloned().collect();
        let levels = vec![10, 100, 1000, 10000];
        let total_channels = channels.len();

        for (ch_idx, channel) in channels.iter().enumerate() {
            let channel_data = &data[channel];
            let lod_file_path = dir.join(format!("{}.lod", channel));
            let mut file = File::create(lod_file_path)?;

            progress_callback(
                ch_idx as f32 / total_channels as f32,
                &format!("LOD 生成中: {} ({}/{})", channel, ch_idx + 1, total_channels),
            );

            for &step in &levels {
                let buckets = channel_data.len().div_ceil(step);
                for i in 0..buckets {
                    let start = i * step;
                    let end = ((i + 1) * step).min(channel_data.len());
                    let slice = &channel_data[start..end];

                    let mut min = f32::MAX;
                    let mut max = f32::MIN;
                    for &val in slice {
                        let v = val as f32;
                        if v < min {
                            min = v;
                        }
                        if v > max {
                            max = v;
                        }
                    }

                    let pair = MinMaxPair { min, max };
                    let bytes: [u8; 8] = unsafe { std::mem::transmute(pair) };
                    file.write_all(&bytes)?;
                }
            }
        }

        let meta = LodMetadata {
            original_file: original_file.to_string(),
            total_points,
            channels,
            levels,
        };

        let meta_json = serde_json::to_string_pretty(&meta).unwrap();
        fs::write(dir.join("meta.json"), meta_json)?;

        Ok(meta)
    }
}
