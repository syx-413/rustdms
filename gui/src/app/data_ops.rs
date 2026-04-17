use super::WaveformApp;
use crate::data_loader::load_waveform_data;
use crate::helpers::{downsample_minmax, generate_default_color};
use crate::toast::ToastNotificationType;
use crate::types::{
    ChannelGroup, FftPeak, FftWindowType, LoadingProgress, LoadingState, PerformanceStats,
    PickerMode, YRangeMode,
};
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::{Arc, mpsc};

impl WaveformApp {
    fn fft_window_value(window_type: FftWindowType, i: usize, len: usize) -> f64 {
        if len <= 1 {
            return 1.0;
        }
        let phase = 2.0 * std::f64::consts::PI * i as f64 / ((len - 1) as f64);
        match window_type {
            FftWindowType::Rectangular => 1.0,
            FftWindowType::Hann => 0.5 * (1.0 - phase.cos()),
            FftWindowType::Hamming => 0.54 - 0.46 * phase.cos(),
            FftWindowType::Blackman => 0.42 - 0.5 * phase.cos() + 0.08 * (2.0 * phase).cos(),
        }
    }

    fn find_top_fft_peaks(freqs: &[f64], mags: &[f64], max_count: usize) -> Vec<FftPeak> {
        if freqs.len() < 3 || mags.len() < 3 {
            return Vec::new();
        }

        let mut peaks = Vec::new();
        for i in 1..mags.len() - 1 {
            let current = mags[i];
            if freqs[i] <= 0.0 {
                continue;
            }
            if current > mags[i - 1] && current >= mags[i + 1] {
                peaks.push(FftPeak {
                    freq: freqs[i],
                    mag: current,
                });
            }
        }

        peaks.sort_by(|a, b| {
            b.mag
                .partial_cmp(&a.mag)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        peaks.truncate(max_count);
        peaks
    }

    pub fn show_toast(
        &mut self,
        message: String,
        dialog_type: ToastNotificationType,
        duration: f32,
    ) {
        self.toast_notification =
            crate::toast::ToastNotification::new(message, dialog_type, duration);
    }

    pub fn get_raw_value_at_time(&self, channel: &str, time_ms: f64) -> Option<f64> {
        let data = self.raw_data.get(channel)?;
        let exact_index = time_ms / self.ms_per_point;
        if exact_index < 0.0 {
            return Some(data.first().copied().unwrap_or(0.0));
        }
        let idx_floor = exact_index.floor() as usize;
        let idx_ceil = exact_index.ceil() as usize;
        if idx_floor >= data.len() {
            return Some(data.last().copied().unwrap_or(0.0));
        }
        let val_floor = data[idx_floor];
        let val_ceil = if idx_ceil < data.len() {
            data[idx_ceil]
        } else {
            val_floor
        };
        let fraction = exact_index - idx_floor as f64;
        Some(val_floor + (val_ceil - val_floor) * fraction)
    }

    pub fn get_channel_color(&self, name: &str) -> egui::Color32 {
        self.channel_colors
            .get(name)
            .copied()
            .unwrap_or_else(|| generate_default_color(name))
    }

    pub fn load_and_reinitialize(&mut self, file_path: &str) {
        let path = Path::new(file_path);
        if !path.exists() {
            self.show_toast(
                format!("文件不存在: {}", file_path),
                ToastNotificationType::Error,
                10.0,
            );
            return;
        }

        let (data_tx, data_rx) = mpsc::channel();
        let (prog_tx, prog_rx) = mpsc::channel();
        let path_clone = file_path.to_string();

        self.loading_state = LoadingState::Loading(LoadingProgress {
            percentage: 0.0,
            message: "准备中...".to_string(),
        });
        self.loading_receiver = Some(data_rx);
        self.progress_receiver = Some(prog_rx);

        let default_ms_per_point = self.ms_per_point;

        std::thread::spawn(move || {
            let current_sample_rate = 1.0 / (default_ms_per_point / 1000.0);

            let result = load_waveform_data(&path_clone, |pct, msg| {
                let _ = prog_tx.send(LoadingProgress {
                    percentage: pct,
                    message: msg.to_string(),
                });
            });

            match result {
                Ok((data, rate)) => {
                    let final_rate = if rate > 0.0 {
                        rate
                    } else {
                        current_sample_rate
                    };

                    let manager = crate::lod::LodManager::new();
                    let max_pts = data.values().map(|v| v.len()).max().unwrap_or(0);
                    if max_pts > 1_000_000 && !manager.is_lod_available(&path_clone) {
                        let p_tx = prog_tx.clone();
                        if let Err(e) = crate::lod::LodGenerator::generate(
                            &path_clone,
                            &data,
                            &manager,
                            move |pct, msg| {
                                let _ = p_tx.send(LoadingProgress {
                                    percentage: pct,
                                    message: msg.to_string(),
                                });
                            },
                        ) {
                            println!("LOD Gen Error: {}", e);
                        }
                    }
                    let _ = data_tx.send(Ok((data, final_rate)));
                }
                Err(e) => {
                    let _ = data_tx.send(Err(e.to_string()));
                }
            }
        });
    }

    pub fn handle_loaded_data(&mut self, raw_data: HashMap<String, Vec<f64>>, sample_rate: f64) {
        if sample_rate > 0.0 {
            self.ms_per_point = 1000.0 / sample_rate;
            // 假设默认是 50Hz，更新 cycle 相关的显示
            self.ms_per_cycle = 20.0;
            self.points_per_cycle = self.ms_per_cycle / self.ms_per_point;
        }

        let max_points = raw_data.values().map(|v| v.len()).max().unwrap_or(0);
        if raw_data.is_empty() {
            self.show_toast("文件为空".to_string(), ToastNotificationType::Warning, 5.0);
            return;
        }

        // 优化：不再生成 plot_data，直接使用 raw_data
        let channel_names: Vec<String> = raw_data.keys().cloned().collect();
        let mut channel_groups = HashMap::new();
        for name in &channel_names {
            channel_groups.insert(name.clone(), ChannelGroup::from_channel_name(name));
        }
        let mut sorted_names = channel_names.clone();
        sorted_names.sort_by(|a, b| {
            let group_a = channel_groups.get(a).unwrap();
            let group_b = channel_groups.get(b).unwrap();
            let group_order = |g: &ChannelGroup| match g {
                ChannelGroup::SystemVoltage => 0,
                ChannelGroup::SystemCurrent => 1,
                ChannelGroup::LoadCurrent => 2,
                ChannelGroup::CompCurrent => 3,
                ChannelGroup::RefCurrent => 4,
                ChannelGroup::Modulation => 5,
                ChannelGroup::ErrorCurrent => 6,
                ChannelGroup::Other => 7,
            };
            group_order(group_a)
                .cmp(&group_order(group_b))
                .then_with(|| a.cmp(b))
        });

        let mut colors_map = HashMap::new();
        for name in &sorted_names {
            colors_map.insert(name.clone(), generate_default_color(name));
        }

        // 尝试保留之前的选择，如果这些通道在新数据中存在的话
        let mut selected_channels = HashSet::new();
        for name in &self.selected_channels {
            if sorted_names.iter().any(|n| n == name) {
                selected_channels.insert(name.clone());
            }
        }

        // 如果没有保留任何通道，或者没有之前的选择，则选择第一个通道
        if selected_channels.is_empty()
            && let Some(first) = sorted_names.first()
        {
            selected_channels.insert(first.clone());
        }

        let total_dur = max_points as f64 * self.ms_per_point;
        let init_width = 3.0 * self.ms_per_cycle;

        let mut overview_map = HashMap::new();
        let mut channel_peak_abs = HashMap::new();
        // 优化：直接使用引用而不是克隆数据，downsample_minmax 已经接受 slice
        for name in &channel_names {
            if let Some(data) = raw_data.get(name) {
                let peak_abs = data
                    .iter()
                    .fold(0.0_f64, |max_abs, &value| max_abs.max(value.abs()));
                let pts: Arc<[egui_plot::PlotPoint]> = Arc::from(
                    downsample_minmax(data, 0, data.len(), 2000, self.ms_per_point)
                        .into_iter()
                        .map(Into::into)
                        .collect::<Vec<egui_plot::PlotPoint>>(),
                );
                channel_peak_abs.insert(name.clone(), peak_abs);
                overview_map.insert(name.clone(), pts);
            }
        }

        self.raw_data = raw_data;
        self.overview_data = overview_map;
        self.channel_peak_abs = channel_peak_abs;
        self.channel_names = sorted_names;
        self.channel_groups = channel_groups;
        self.selected_channels = selected_channels;
        self.channel_colors = colors_map;
        self.total_duration_ms = total_dur;
        self.x_min = 0.0;
        self.x_max = init_width.min(total_dur);
        self.scroll_offset = 0.0;
        self.display_width_ms = init_width;
        self.should_set_plot_x_bounds = true;
        self.cached_downsampled_data.clear();
        self.cached_range = (0.0, 0.0);
        self.perf_stats = PerformanceStats::default();
        self.selected_x_range_preset = Some(0);
        self.show_cursors = false;
        self.cursor_a = None;
        self.cursor_b = None;
        self.measurement_source = None;

        if let Some(path) = &self.current_file_path {
            self.config.last_file_path = Some(path.clone());
            let _ = self.config.save();
            if self.lod_manager.is_lod_available(path) {
                self.lod_meta = self.lod_manager.load_metadata(path).ok();
            } else {
                self.lod_meta = None;
            }
        }

        self.loading_state = LoadingState::Idle;
        self.loading_receiver = None;
        self.progress_receiver = None;

        self.auto_scale_y();

        let f_name = if let Some(path) = &self.current_file_path {
            Path::new(path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        } else {
            "未知".to_string()
        };

        self.show_toast(
            format!("加载成功!\n文件: {}\n点数: {}", f_name, max_points),
            ToastNotificationType::Success,
            5.0,
        );
    }

    pub fn get_displayed_points_for_channel(
        &mut self,
        channel: &str,
    ) -> Arc<[egui_plot::PlotPoint]> {
        let data = match self.raw_data.get(channel) {
            Some(d) => d,
            None => return Arc::from([]),
        };
        let len = data.len();
        let buf = (self.display_width_ms * 0.1).max(2.0);
        let l_min = (self.x_min - buf).max(0.0);
        let l_max = self.x_max + buf;

        let inv_ms = 1.0 / self.ms_per_point;
        let s_idx = ((l_min * inv_ms).floor() as usize).min(len);
        let e_idx = ((l_max * inv_ms).ceil() as usize).min(len);

        if s_idx >= e_idx || len == 0 {
            return Arc::from([]);
        }

        let changed =
            (self.cached_range.0 - l_min).abs() > 0.5 || (self.cached_range.1 - l_max).abs() > 0.5;
        if !changed && let Some(cached) = self.cached_downsampled_data.get(channel) {
            self.perf_stats.cache_hits += 1;
            return Arc::clone(cached);
        }

        self.perf_stats.cache_misses += 1;
        let num_visible = e_idx - s_idx;
        let mut downsampled: Vec<egui_plot::PlotPoint> = Vec::new();
        let mut used_lod = false;

        if let Some(meta) = &self.lod_meta
            && let Some(path) = &self.current_file_path
            && num_visible > self.max_plot_points * 2
            && let Some(level_idx) = meta
                .levels
                .iter()
                .position(|&step| (num_visible / step) <= self.max_plot_points)
        {
            let level = level_idx + 1;
            let step = meta.levels[level_idx];
            let start_bucket = s_idx / step;
            let end_bucket = e_idx.div_ceil(step);

            if let Ok(lod_points) =
                self.lod_manager
                    .read_lod_segment(path, channel, level, start_bucket, end_bucket)
            {
                downsampled = lod_points
                    .into_iter()
                    .map(|[idx, val]| egui_plot::PlotPoint::new(idx * self.ms_per_point, val))
                    .collect();
                used_lod = true;
            }
        }

        if !used_lod {
            downsampled = if (e_idx - s_idx) > self.max_plot_points * 2 {
                downsample_minmax(
                    data,
                    s_idx,
                    e_idx,
                    self.max_plot_points / 2,
                    self.ms_per_point,
                )
                .into_iter()
                .map(Into::into)
                .collect()
            } else {
                data[s_idx..e_idx]
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| {
                        egui_plot::PlotPoint::new((s_idx + i) as f64 * self.ms_per_point, v)
                    })
                    .collect()
            };
        }

        let downsampled: Arc<[egui_plot::PlotPoint]> = Arc::from(downsampled);
        self.cached_downsampled_data
            .insert(channel.to_string(), Arc::clone(&downsampled));
        downsampled
    }

    #[allow(dead_code)]
    pub fn select_group(&mut self, group: ChannelGroup) {
        self.selected_channels.clear();
        for name in &self.channel_names {
            if self.channel_groups.get(name) == Some(&group) {
                self.selected_channels.insert(name.clone());
            }
        }
        self.scroll_offset = 0.0;
        self.display_width_ms = 3.0 * self.ms_per_cycle;
        self.x_min = 0.0;
        self.x_max = self.display_width_ms.min(self.total_duration_ms);
        self.should_set_plot_x_bounds = true;
        self.selected_x_range_preset = Some(0);
    }

    pub fn invalidate_cache_if_needed(&mut self, new_min: f64, new_max: f64) {
        let cur_w = self.cached_range.1 - self.cached_range.0;
        let new_w = new_max - new_min;
        if (cur_w - new_w).abs() / cur_w.max(0.1) > 0.2
            || (new_min - self.cached_range.0).abs() > cur_w * 0.5
        {
            self.cached_downsampled_data.clear();
        }
    }

    pub fn auto_scale_y(&mut self) {
        let max_abs_val = self
            .selected_channels
            .iter()
            .filter_map(|channel| self.channel_peak_abs.get(channel).copied())
            .fold(0.0_f64, f64::max);

        if max_abs_val > 0.0 {
            let range = (max_abs_val * 1.1).ceil();
            self.y_range_mode = YRangeMode::Fixed(range);
            self.should_set_plot_x_bounds = true;
        }
    }

    /// Compute FFT for the selected channels between start_ms and end_ms
    pub fn compute_fft(
        &mut self,
        channels: &[String],
        start_ms: f64,
        end_ms: f64,
        window_type: FftWindowType,
    ) -> Result<(), String> {
        if channels.is_empty() {
            return Err("请至少选择一个通道进行FFT分析".to_string());
        }
        if start_ms >= end_ms {
            return Err("起始时间必须小于结束时间".to_string());
        }

        let sample_rate = 1000.0 / self.ms_per_point; // Hz

        // Prepare planner
        let mut planner = realfft::RealFftPlanner::<f64>::new();

        let mut results = Vec::new();
        for ch in channels {
            let data = match self.raw_data.get(ch) {
                Some(d) => d,
                None => return Err(format!("未找到通道数据: {}", ch)),
            };

            let start_idx = ((start_ms / self.ms_per_point).round() as isize).max(0) as usize;
            let end_idx = ((end_ms / self.ms_per_point).round() as isize).max(0) as usize;
            let end_idx = end_idx.min(data.len());
            if end_idx <= start_idx || start_idx >= data.len() {
                return Err(format!("时间范围超出通道 {} 数据范围", ch));
            }
            let len = end_idx - start_idx;
            // FFT length: next power of two >= len
            let mut nfft = len.next_power_of_two();
            if nfft < 2 {
                nfft = 2;
            }

            // Prepare input with window and zero padding
            let mut input = vec![0.0_f64; nfft];
            for i in 0..len {
                let mut v = data[start_idx + i];
                let w = Self::fft_window_value(window_type, i, len);
                v *= w;
                input[i] = v;
            }

            // Plan and execute real FFT
            let r2c = planner.plan_fft_forward(nfft);
            let mut spectrum = r2c.make_output_vec();
            r2c.process(&mut input, &mut spectrum)
                .map_err(|e| format!("FFT 计算失败: {}", e))?;

            // magnitudes up to Nyquist (inclusive)
            // Compute single-sided amplitude spectrum in the same units as the input (e.g. volts).
            // Scaling used:
            //  - raw mag = |X_k| / N
            //  - single-sided: multiply bins 1..N/2-1 by 2 (DC and Nyquist not doubled)
            //  - if Hann window used, compensate by dividing by the window's coherent gain (sum(w)/len)
            let half = spectrum.len();
            let mut mags = Vec::with_capacity(half);

            // compute coherent gain for the applied window (if any)
            let sum_w = (0..len)
                .map(|i| Self::fft_window_value(window_type, i, len))
                .sum::<f64>();
            let cg = {
                let g = sum_w / (len as f64);
                if g == 0.0 { 1.0 } else { g }
            };

            for (k, c) in spectrum.iter().enumerate() {
                // base magnitude (scaled by N)
                let mut mag = (c.re * c.re + c.im * c.im).sqrt() / (nfft as f64);
                // compensate window coherent gain so result matches input amplitude units
                mag /= cg;
                // single-sided: double non-DC and non-Nyquist bins to conserve total energy
                if k != 0 && k != (half - 1) {
                    mag *= 2.0;
                }
                mags.push(mag);
            }

            // frequencies (0..Nyquist)
            let freqs: Vec<f64> = (0..half)
                .map(|k| (k as f64) * sample_rate / (nfft as f64))
                .collect();

            // pick color
            let color = self
                .channel_colors
                .get(ch)
                .copied()
                .unwrap_or(egui::Color32::from_rgb(200, 200, 200));

            results.push((ch.clone(), freqs, mags, color));
        }

        // Consolidate frequencies (use frequencies from first trace)
        if results.is_empty() {
            return Err("没有生成FFT结果".to_string());
        }
        let freqs = results[0].1.clone();
        let nfft = (freqs.len().saturating_sub(1)) * 2;
        let resolution_hz = if nfft > 0 {
            sample_rate / nfft as f64
        } else {
            0.0
        };
        let mut traces = Vec::new();

        use std::cmp::Ordering;
        for (name, _f, mags, color) in results {
            // find peak
            let mut peak_idx: usize = 1.min(mags.len().saturating_sub(1));
            let mut peak_mag = 0.0_f64;
            for (i, &m) in mags.iter().enumerate().skip(1) {
                if m.partial_cmp(&peak_mag).unwrap_or(Ordering::Equal) == Ordering::Greater {
                    peak_mag = m;
                    peak_idx = i;
                }
            }
            let peak_freq = freqs.get(peak_idx).copied().unwrap_or(0.0);
            let top_peaks = Self::find_top_fft_peaks(&freqs, &mags, 5);

            let rgba = color.to_array();
            traces.push(crate::types::FftTrace {
                name: name.clone(),
                mags,
                color: [rgba[0], rgba[1], rgba[2], rgba[3]],
                peak_freq,
                peak_mag,
                top_peaks,
            });
        }

        self.fft_results = Some(crate::types::FftResults {
            freqs,
            traces,
            sample_rate_hz: sample_rate,
            nfft,
            resolution_hz,
            start_ms,
            end_ms,
            window_type,
        });
        self.show_fft_window = true;
        Ok(())
    }

    /// 导出已加载的数据到CSV文件，支持进度回调
    #[allow(dead_code)]
    pub fn export_to_csv<F>(&self, file_path: &str, progress_callback: F) -> Result<(), String>
    where
        F: Fn(f32, &str), // 进度回调函数: (进度百分比, 状态消息)
    {
        let file = File::create(file_path).map_err(|e| format!("创建文件失败: {}", e))?;
        let mut writer = BufWriter::new(file);

        // 获取所有通道名称（按当前排序顺序）
        let mut channels_to_export = Vec::new();
        for name in &self.channel_names {
            if self.raw_data.contains_key(name) {
                channels_to_export.push(name.clone());
            }
        }

        if channels_to_export.is_empty() {
            return Err("没有可导出的数据".to_string());
        }

        // 写入CSV头部
        let header = channels_to_export.join(",");
        writeln!(writer, "{}", header).map_err(|e| format!("写入头部失败: {}", e))?;

        // 获取最大数据长度
        let max_len = channels_to_export
            .iter()
            .filter_map(|name| self.raw_data.get(name))
            .map(|data| data.len())
            .max()
            .unwrap_or(0);

        if max_len == 0 {
            return Err("没有可导出的数据".to_string());
        }

        // 写入数据行
        for i in 0..max_len {
            let mut row = Vec::new();
            for channel_name in &channels_to_export {
                if let Some(data) = self.raw_data.get(channel_name) {
                    if i < data.len() {
                        row.push(data[i].to_string());
                    } else {
                        row.push("".to_string()); // 如果数据不够长，填空值
                    }
                } else {
                    row.push("".to_string());
                }
            }
            writeln!(writer, "{}", row.join(","))
                .map_err(|e| format!("写入数据行 {} 失败: {}", i, e))?;
            // 每1000行更新一次进度（或每1%）
            if i % 1000 == 0 || i == max_len - 1 {
                let progress = (i as f32) / (max_len as f32);
                let message = format!("导出进度: {:.1}%", progress * 100.0);
                progress_callback(progress, &message);
            }
        }

        writer.flush().map_err(|e| format!("刷新文件失败: {}", e))?;

        // 完成进度
        progress_callback(1.0, "导出完成");

        Ok(())
    }
}

// 独立的导出函数，可以在后台线程中使用
fn export_data_to_csv<F>(
    raw_data: &HashMap<String, Vec<f64>>,
    channel_names: &[String],
    file_path: &str,
    progress_callback: F,
) -> Result<(), String>
where
    F: Fn(f32, &str),
{
    use std::fs::File;
    use std::io::{BufWriter, Write};

    let file = File::create(file_path).map_err(|e| format!("创建文件失败: {}", e))?;
    let mut writer = BufWriter::new(file);

    // 获取所有通道名称（按当前排序顺序）
    let mut channels_to_export = Vec::new();
    for name in channel_names {
        if raw_data.contains_key(name) {
            channels_to_export.push(name.clone());
        }
    }

    if channels_to_export.is_empty() {
        return Err("没有可导出的数据".to_string());
    }

    // 写入CSV头部
    let header = channels_to_export.join(",");
    writeln!(writer, "{}", header).map_err(|e| format!("写入头部失败: {}", e))?;

    // 获取最大数据长度
    let max_len = channels_to_export
        .iter()
        .filter_map(|name| raw_data.get(name))
        .map(|data| data.len())
        .max()
        .unwrap_or(0);

    if max_len == 0 {
        return Err("没有可导出的数据".to_string());
    }

    // 写入数据行
    for i in 0..max_len {
        let mut row = Vec::new();
        for channel_name in &channels_to_export {
            if let Some(data) = raw_data.get(channel_name) {
                if i < data.len() {
                    row.push(data[i].to_string());
                } else {
                    row.push("".to_string()); // 如果数据不够长，填空值
                }
            } else {
                row.push("".to_string());
            }
        }
        writeln!(writer, "{}", row.join(","))
            .map_err(|e| format!("写入数据行 {} 失败: {}", i, e))?;
        // 每1000行更新一次进度（或每1%）
        if i % 1000 == 0 || i == max_len - 1 {
            let progress = (i as f32) / (max_len as f32);
            let message = format!("导出进度: {:.1}%", progress * 100.0);
            progress_callback(progress, &message);
        }
    }

    writer.flush().map_err(|e| format!("刷新文件失败: {}", e))?;

    // 完成进度
    progress_callback(1.0, "导出完成");

    Ok(())
}

impl WaveformApp {
    pub fn process_background_events(&mut self) {
        // 处理导出进度更新
        let export_messages: Option<Vec<(f32, String)>> =
            if let Some(rx) = &self.export_progress_receiver {
                let mut messages = Vec::new();
                while let Ok((progress, message)) = rx.try_recv() {
                    messages.push((progress, message));
                }
                if !messages.is_empty() {
                    Some(messages)
                } else {
                    None
                }
            } else {
                None
            };

        // 处理收集到的导出消息
        if let Some(messages) = export_messages {
            for (progress, message) in messages {
                // 检查是否是错误消息（progress为-1.0表示错误或完成）
                if progress == -1.0 {
                    // 这是错误消息或完成消息
                    if message != "success" {
                        // 显示错误
                        self.show_toast(
                            format!("❌ 导出失败: {}", message),
                            ToastNotificationType::Error,
                            5.0,
                        );
                    } else {
                        // 成功完成
                        self.show_toast(
                            "✅ 数据导出完成".to_string(),
                            ToastNotificationType::Success,
                            4.0,
                        );
                    }
                    // 清理接收器
                    self.export_progress_receiver = None;
                    break; // Exit the loop since we cleaned up the receiver
                } else {
                    // 进度更新
                    self.loading_state = LoadingState::Loading(LoadingProgress {
                        percentage: progress,
                        message,
                    });
                }
            }
        }

        // 处理加载进度更新
        if let Some(rx) = &self.progress_receiver {
            while let Ok(prog) = rx.try_recv() {
                self.loading_state = LoadingState::Loading(prog);
            }
        }

        if let Some(rx) = &self.loading_receiver
            && let Ok(result) = rx.try_recv()
        {
            match result {
                Ok((data, rate)) => {
                    self.handle_loaded_data(data, rate);
                }
                Err(e) => {
                    self.loading_state = LoadingState::Error(e.clone());
                    self.show_toast(
                        format!("加载失败: {}", e),
                        ToastNotificationType::Error,
                        5.0,
                    );
                    self.loading_receiver = None;
                    self.progress_receiver = None;
                }
            }
        }
        if let Some(path_buf) = self.file_dialog.take_picked() {
            let path_str = path_buf.to_string_lossy().into_owned();
            if self.picker_mode == PickerMode::OpenDataFile {
                self.current_file_path = Some(path_str.clone());
                // Use existing load_and_reinitialize; it will respect config.external_cli_path if configured
                self.load_and_reinitialize(&path_str);
            } else if self.picker_mode == PickerMode::SetExternalToolCli {
                self.config.external_cli_path = Some(path_str.clone());
                let _ = self.config.save();
                self.show_toast(
                    format!("已设置 CLI 工具: {}", path_str),
                    ToastNotificationType::Success,
                    3.0,
                );
            } else if self.picker_mode == PickerMode::ExportData {
                // 确保文件有 .csv 扩展名
                let path_with_extension = if !path_str.to_lowercase().ends_with(".csv") {
                    format!("{}.csv", path_str)
                } else {
                    path_str.clone()
                };

                // 在后台线程中导出当前已加载的数据，以便显示进度
                let path_clone = path_with_extension.clone();
                let raw_data_clone = self.raw_data.clone();
                let channel_names_clone = self.channel_names.clone();

                // 创建通道用于进度更新
                let (tx, rx) = mpsc::channel();

                // 启动后台导出线程
                std::thread::spawn(move || {
                    // 直接调用导出函数
                    let result = export_data_to_csv(
                        &raw_data_clone,
                        &channel_names_clone,
                        &path_clone,
                        |progress, message| {
                            let _ = tx.send((progress, message.to_string()));
                        },
                    );

                    // 发送完成信号
                    let _ = tx.send((1.0, "完成".to_string()));
                    let _ = tx.send((-1.0, result.err().unwrap_or_else(|| "success".to_string())));
                });

                // 保存接收端用于后续处理
                self.export_progress_receiver = Some(rx);
            }
            self.picker_mode = PickerMode::None;
        }
    }
}
