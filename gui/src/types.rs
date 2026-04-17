use serde::{Deserialize, Serialize};
// Y轴范围模式
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum YRangeMode {
    Auto,
    Fixed(f64),
}
// 通道分组
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ChannelGroup {
    SystemVoltage,
    SystemCurrent,
    LoadCurrent,
    CompCurrent,
    RefCurrent,
    Modulation,
    ErrorCurrent,
    Other,
}

impl ChannelGroup {
    pub fn from_channel_name(name: &str) -> Self {
        if name.contains("系统电压") {
            ChannelGroup::SystemVoltage
        } else if name.contains("系统电流") {
            ChannelGroup::SystemCurrent
        } else if name.contains("负载电流") {
            ChannelGroup::LoadCurrent
        } else if name.contains("补偿电流") {
            ChannelGroup::CompCurrent
        } else if name.contains("参考电流") {
            ChannelGroup::RefCurrent
        } else if name.contains("调制波") {
            ChannelGroup::Modulation
        } else if name.contains("误差电流") {
            ChannelGroup::ErrorCurrent
        } else {
            ChannelGroup::Other
        }
    }
}

// 性能统计
#[derive(Debug, Default)]
pub struct PerformanceStats {
    pub downsample_time_ms: f64,
    pub render_time_ms: f64,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub total_rendered_points: usize,
}

impl PerformanceStats {
    pub fn reset_frame_stats(&mut self) {
        self.downsample_time_ms = 0.0;
        self.render_time_ms = 0.0;
        self.total_rendered_points = 0;
    }
}
// 文件选择模式枚举
#[derive(Debug, PartialEq, Eq)]
pub enum PickerMode {
    None,
    OpenDataFile,       // 打开 CSV
    SetExternalToolCli, // 设置 CLI 工具路径
    ExportData,         // 导出数据
}

// 加载进度信息
#[derive(Debug, Clone)]
pub struct LoadingProgress {
    pub percentage: f32, // 0.0 到 1.0
    pub message: String,
}

// FFT 结果数据结构
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FftDisplayMode {
    Linear,
    Db,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FftWindowType {
    Rectangular,
    Hann,
    Hamming,
    Blackman,
}

impl FftWindowType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rectangular => "矩形窗",
            Self::Hann => "Hann 窗",
            Self::Hamming => "Hamming 窗",
            Self::Blackman => "Blackman 窗",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FftPeak {
    pub freq: f64,
    pub mag: f64,
}

#[derive(Debug, Clone)]
pub struct FftTrace {
    pub name: String,
    pub mags: Vec<f64>,
    // Color stored as RGBA bytes for portability
    pub color: [u8; 4],
    // peak info (computed at FFT time)
    pub peak_freq: f64,
    pub peak_mag: f64,
    pub top_peaks: Vec<FftPeak>,
}

#[derive(Debug, Clone)]
pub struct FftResults {
    pub freqs: Vec<f64>,
    pub traces: Vec<FftTrace>,
    pub sample_rate_hz: f64,
    pub nfft: usize,
    pub resolution_hz: f64,
    pub start_ms: f64,
    pub end_ms: f64,
    pub window_type: FftWindowType,
}

// 加载状态
#[derive(Debug)]
pub enum LoadingState {
    Idle,
    Loading(LoadingProgress),
    #[allow(dead_code)]
    Error(String),
}
// 标记信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Marker {
    pub time: f64,
    pub value: f64,
    pub text: String,
    pub color: [u8; 4],
    #[serde(default)]
    pub channel: Option<String>,
}
