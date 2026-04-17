mod data_ops;
mod ui_channel_selector;
mod ui_fft;
mod ui_help;
mod ui_marker_editor;
mod ui_panels;
mod ui_plot;
mod ui_toolbar;

use crate::config::AppConfig;
use crate::toast::ToastNotification;
use crate::types::{LoadingProgress, LoadingState, PerformanceStats, PickerMode, YRangeMode};
use eframe::egui;
use egui_file_dialog::FileDialog;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};

type LoadResult = Result<(HashMap<String, Vec<f64>>, f64), String>;
type LoadRx = mpsc::Receiver<LoadResult>;

pub struct WaveformApp {
    // --- 采样率配置 (动态) ---
    pub points_per_cycle: f64,
    pub ms_per_cycle: f64,
    pub ms_per_point: f64,

    // --- 数据部分 ---
    raw_data: HashMap<String, Vec<f64>>,
    overview_data: HashMap<String, Arc<[egui_plot::PlotPoint]>>,
    channel_peak_abs: HashMap<String, f64>,
    selected_channels: HashSet<String>,
    channel_names: Vec<String>,
    channel_groups: HashMap<String, crate::types::ChannelGroup>,

    // --- 视图控制部分 ---
    x_min: f64,
    x_max: f64,
    total_duration_ms: f64,
    pub should_set_plot_x_bounds: bool,
    pub scroll_offset: f64,
    pub display_width_ms: f64,
    max_plot_points: usize,

    // 缓存相关
    cached_downsampled_data: HashMap<String, Arc<[egui_plot::PlotPoint]>>,
    cached_range: (f64, f64),

    // --- 工具与状态 ---
    file_dialog: FileDialog,
    picker_mode: PickerMode,
    current_file_path: Option<String>,
    y_range_mode: YRangeMode,
    config: AppConfig,
    perf_stats: PerformanceStats,
    selected_x_range_preset: Option<usize>,
    toast_notification: ToastNotification,

    // --- 测量工具状态 ---
    show_cursors: bool,
    cursor_a: Option<f64>,
    cursor_b: Option<f64>,
    measurement_source: Option<String>,

    // --- 标记工具状态 ---
    pub show_markers: bool,
    pub markers: Vec<crate::types::Marker>,
    pub editing_marker_idx: Option<usize>,

    // --- FFT 分析 ---
    show_fft_setup: bool,
    show_fft_window: bool,
    fft_selected_channels: Vec<String>,
    fft_start_ms: Option<f64>,
    fft_end_ms: Option<f64>,
    fft_window_type: crate::types::FftWindowType,
    fft_results: Option<crate::types::FftResults>,
    fft_display_mode: crate::types::FftDisplayMode,
    fft_show_peaks: bool,
    fft_freq_min_hz: f64,
    fft_freq_max_hz: f64,

    // --- 颜色与通道管理 ---
    channel_colors: HashMap<String, egui::Color32>,
    show_color_settings: bool,
    show_channel_selector: bool,
    channel_filter: String,

    // --- 后台加载 ---
    loading_state: LoadingState,
    loading_receiver: Option<LoadRx>,
    progress_receiver: Option<mpsc::Receiver<LoadingProgress>>,
    export_progress_receiver: Option<mpsc::Receiver<(f32, String)>>,

    // --- 其他 UI 状态 ---
    show_help: bool,

    // --- LOD 相关 ---
    lod_manager: crate::lod::LodManager,
    lod_meta: Option<crate::lod::LodMetadata>,
}

impl WaveformApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let (mut config, load_error) = AppConfig::load();
        if matches!(config.default_y_range, YRangeMode::Auto) {
            config.default_y_range = YRangeMode::Fixed(8000.0);
        }
        let max_plot_points = config.max_plot_points;
        let y_range_mode = config.default_y_range;
        let points_per_cycle = 128.0;
        let ms_per_cycle = 20.0;
        let ms_per_point = ms_per_cycle / points_per_cycle;
        let initial_width_ms = 3.0 * ms_per_cycle;

        let mut app = Self {
            points_per_cycle,
            ms_per_cycle,
            ms_per_point,

            file_dialog: FileDialog::new(),
            picker_mode: PickerMode::None,
            raw_data: HashMap::new(),
            overview_data: HashMap::new(),
            channel_peak_abs: HashMap::new(),
            selected_channels: HashSet::new(),
            channel_names: Vec::new(),
            channel_groups: HashMap::new(),
            x_min: 0.0,
            x_max: 0.0,
            total_duration_ms: 0.0,
            should_set_plot_x_bounds: true,
            scroll_offset: 0.0,
            display_width_ms: initial_width_ms,
            max_plot_points,
            cached_downsampled_data: HashMap::new(),
            cached_range: (0.0, 0.0),
            current_file_path: config.last_file_path.clone(),
            y_range_mode,
            config,
            perf_stats: PerformanceStats::default(),
            selected_x_range_preset: None,
            toast_notification: ToastNotification::default(),
            show_cursors: false,
            cursor_a: None,
            cursor_b: None,
            measurement_source: None,
            show_markers: false,
            markers: Vec::new(),
            editing_marker_idx: None,
            // FFT
            show_fft_setup: false,
            show_fft_window: false,
            fft_selected_channels: Vec::new(),
            fft_start_ms: None,
            fft_end_ms: None,
            fft_window_type: crate::types::FftWindowType::Hann,
            fft_results: None,
            fft_display_mode: crate::types::FftDisplayMode::Linear,
            fft_show_peaks: true,
            fft_freq_min_hz: 0.0,
            fft_freq_max_hz: 2500.0,
            channel_colors: HashMap::new(),
            show_color_settings: false,
            show_channel_selector: false,
            channel_filter: String::new(),
            loading_state: LoadingState::Idle,
            loading_receiver: None,
            progress_receiver: None,
            export_progress_receiver: None,
            show_help: false,
            lod_manager: crate::lod::LodManager::new(),
            lod_meta: None,
        };

        if let Some(last_file) = app
            .current_file_path
            .clone()
            .filter(|p| std::path::Path::new(p).exists())
        {
            app.load_and_reinitialize(&last_file);
        }
        if let Some(err_msg) = load_error {
            app.show_toast(err_msg, crate::toast::ToastNotificationType::Warning, 5.0);
        }
        app
    }
}

impl eframe::App for WaveformApp {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();
        self.process_background_events();

        let max_ms = self.total_duration_ms;
        self.display_width_ms = self.display_width_ms.max(0.1).min(max_ms);
        let max_scroll = (max_ms - self.display_width_ms).max(0.0);
        if !self.should_set_plot_x_bounds {
            self.scroll_offset = self.scroll_offset.clamp(0.0, max_scroll);
        }

        let invalid = self
            .measurement_source
            .as_ref()
            .is_none_or(|s| !self.selected_channels.contains(s));
        if invalid && !self.selected_channels.is_empty() {
            self.measurement_source = self.selected_channels.iter().next().cloned();
        }

        egui::CentralPanel::default().show_inside(root_ui, |ui| {
            self.render_toolbar(ui, &ctx);
            ui.separator();
            self.render_controls(ui);
            ui.separator();
            self.render_plots(ui, &ctx, max_ms);
        });

        // `render_panels`, `file_dialog`, and `toast_notification` all use panels that map over contexts. Give them ctx.
        // Or wait, some of these might need to be drawn strictly inside `root_ui`!
        // For now, providing `&ctx` works.
        self.render_panels(&ctx);
        self.file_dialog.update(&ctx);
        self.toast_notification.show(&ctx);
    }
}

impl Drop for WaveformApp {
    fn drop(&mut self) {
        if !self.config.keep_lod {
            let _ = self.lod_manager.cleanup_all();
        }
    }
}
