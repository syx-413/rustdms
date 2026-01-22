//! Helper functions for the WaveformApp

use eframe::egui;

/// 生成默认通道颜色
pub fn generate_default_color(name: &str) -> egui::Color32 {
    if name.contains("A相") {
        egui::Color32::from_rgb(255, 200, 0)
    } else if name.contains("B相") {
        egui::Color32::from_rgb(0, 200, 0)
    } else if name.contains("C相") {
        egui::Color32::from_rgb(255, 50, 50)
    } else {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        name.hash(&mut h);
        let v = h.finish();
        egui::Color32::from_rgb(
            ((v & 0xFF) as u8).max(50),
            (((v >> 8) & 0xFF) as u8).max(50),
            (((v >> 16) & 0xFF) as u8).max(50),
        )
    }
}

/// Min-Max 降采样算法 (直接处理原始 f64 数据)
pub fn downsample_minmax(
    data: &[f64],
    start_idx: usize,
    end_idx: usize,
    target_buckets: usize,
    ms_per_point: f64,
) -> Vec<[f64; 2]> {
    let num_points = end_idx.saturating_sub(start_idx);
    if num_points == 0 {
        return Vec::new();
    }
    if num_points <= target_buckets * 2 {
        return data[start_idx..end_idx]
            .iter()
            .enumerate()
            .map(|(i, &v)| [(start_idx + i) as f64 * ms_per_point, v])
            .collect();
    }
    let mut result = Vec::with_capacity(target_buckets * 2);
    let bucket_size = num_points as f64 / target_buckets as f64;
    for i in 0..target_buckets {
        let bucket_start_offset = (i as f64 * bucket_size) as usize;
        let bucket_end_offset = ((i + 1) as f64 * bucket_size) as usize;

        let bucket_start = start_idx + bucket_start_offset;
        let bucket_end = (start_idx + bucket_end_offset).min(end_idx);

        if bucket_start >= bucket_end {
            continue;
        }
        let slice = &data[bucket_start..bucket_end];
        if slice.is_empty() {
            continue;
        }
        // Find min and max in the slice
        let mut min_val = slice[0];
        let mut max_val = slice[0];
        let mut min_local_idx = 0;
        let mut max_local_idx = 0;

        for (j, &val) in slice.iter().enumerate().skip(1) {
            if val < min_val {
                min_val = val;
                min_local_idx = j;
            }
            if val > max_val {
                max_val = val;
                max_local_idx = j;
            }
        }

        let min_global_idx = bucket_start + min_local_idx;
        let max_global_idx = bucket_start + max_local_idx;

        let min_point = [min_global_idx as f64 * ms_per_point, min_val];
        let max_point = [max_global_idx as f64 * ms_per_point, max_val];

        if min_local_idx < max_local_idx {
            result.push(min_point);
            result.push(max_point);
        } else {
            result.push(max_point);
            result.push(min_point);
        }
    }
    result
}
