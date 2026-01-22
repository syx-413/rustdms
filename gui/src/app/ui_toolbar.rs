use super::WaveformApp;
use crate::toast::ToastNotificationType;
use crate::types::{PickerMode, YRangeMode};
use eframe::egui;
use egui_file_dialog::FileDialog;
use std::path::Path;

use std::sync::Arc;

impl WaveformApp {
    pub fn render_toolbar(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        let _response = ui
            .horizontal(|ui| {
                if ui.button("📂 打开数据").clicked() {
                    self.picker_mode = PickerMode::OpenDataFile;
                    let mut d = FileDialog::new()
                        .add_file_filter(
                            "支持的格式 (CSV, TDMS)",
                            Arc::new(|p| {
                                let ext = p
                                    .extension()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_lowercase();
                                ext == "csv" || ext == "tdms"
                            }),
                        )
                        .title("打开数据文件");
                    if let Some(p) = &self.current_file_path
                        && let Some(par) = Path::new(p).parent()
                    {
                        d = d.initial_directory(par.to_path_buf());
                    }
                    self.file_dialog = d;
                    self.file_dialog.pick_file();
                }

                // --- 直接导出已加载数据按钮 ---
                if !self.raw_data.is_empty()
                    && ui
                        .button("💾 导出当前数据")
                        .on_hover_text("导出当前已加载的数据为CSV")
                        .clicked()
                {
                    self.picker_mode = PickerMode::ExportData;
                    let mut d = FileDialog::new()
                        .add_file_filter(
                            "CSV 文件",
                            Arc::new(|p| {
                                p.extension()
                                    .unwrap_or_default()
                                    .eq_ignore_ascii_case("csv")
                            }),
                        )
                        .title("导出当前数据为CSV")
                        .default_file_name("exported_data.csv"); // 默认文件名
                    if let Some(p) = &self.current_file_path
                        && let Some(parent) = Path::new(p).parent()
                    {
                        d = d.initial_directory(parent.to_path_buf());
                    }
                    self.file_dialog = d;
                    self.file_dialog.save_file();
                }

                // ui.separator();

                // '调用工具' 功能已移除，使用“配置路径”菜单进行设置（GUI/CLI）

                // Configuration button (CLI only)
                // if ui
                //     .button("配置路径")
                //     .on_hover_text("配置 CLI 工具路径")
                //     .clicked()
                // {
                //     self.picker_mode = PickerMode::SetExternalToolCli;
                //     let d = FileDialog::new()
                //         .add_file_filter(
                //             "可执行文件",
                //             Arc::new(|p| {
                //                 let ext = p
                //                     .extension()
                //                     .unwrap_or_default()
                //                     .to_string_lossy()
                //                     .to_lowercase();
                //                 ext == "exe" || ext == "bat" || ext == "cmd" || ext == "com"
                //             }),
                //         )
                //         .title("选择 CLI 工具");
                //     self.file_dialog = d;
                //     self.file_dialog.pick_file();
                // }

                // Clear button to reset the external CLI tool path
                // if ui.button("❌").on_hover_text("清除外部工具配置").clicked() {
                //     self.config.external_cli_path = None;
                //     let _ = self.config.save();
                //     self.show_toast(
                //         "已清除 CLI 工具配置".to_string(),
                //         ToastNotificationType::Info,
                //         3.0,
                //     );
                // }

                ui.separator();
                if let Some(p) = &self.current_file_path {
                    let n = Path::new(p)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    ui.label(egui::RichText::new(format!("📄 {}", n)).color(egui::Color32::BLUE))
                        .on_hover_text(p);
                }

                if ui.button("❓ 帮助").clicked() {
                    self.show_help = !self.show_help;
                }
            })
            .response;
    }

    pub fn render_controls(&mut self, ui: &mut egui::Ui) {
        if self.channel_names.is_empty() {
            return;
        }

        ui.vertical(|ui| {
            // --- Row 1: Channel & Group Selection ---
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("📂 通道控制:").strong());

                // Group buttons removed — use the 通道选择 dialog to pick channels

                // Phase Buttons
                if ui.button("ABC相").clicked() {
                    self.selected_channels = self
                        .channel_names
                        .iter()
                        .filter(|n| n.contains("A相") || n.contains("B相") || n.contains("C相"))
                        .cloned()
                        .collect();
                    self.auto_scale_y();
                }
                if ui.button("A相").clicked() {
                    self.selected_channels = self
                        .channel_names
                        .iter()
                        .filter(|n| n.contains("A相"))
                        .cloned()
                        .collect();
                    self.auto_scale_y();
                }
                if ui.button("B相").clicked() {
                    self.selected_channels = self
                        .channel_names
                        .iter()
                        .filter(|n| n.contains("B相"))
                        .cloned()
                        .collect();
                    self.auto_scale_y();
                }
                if ui.button("C相").clicked() {
                    self.selected_channels = self
                        .channel_names
                        .iter()
                        .filter(|n| n.contains("C相"))
                        .cloned()
                        .collect();
                    self.auto_scale_y();
                }
                if ui.button("AB相").clicked() {
                    self.selected_channels = self
                        .channel_names
                        .iter()
                        .filter(|n| n.contains("A相") || n.contains("B相"))
                        .cloned()
                        .collect();
                    self.auto_scale_y();
                }

                ui.separator();

                // Specific Selectors
                if ui.button("📺 通道选择").clicked() {
                    self.show_channel_selector = !self.show_channel_selector;
                }
                // FFT button removed — open FFT via Alt + 右键 (see帮助)
                if ui.button("🎨 颜色设置").clicked() {
                    self.show_color_settings = !self.show_color_settings;
                }
                if ui.button("🗑 清空").clicked() {
                    self.selected_channels.clear();
                }
            });

            ui.add_space(3.0);

            // --- Row 2: Time Axis & Sampling ---
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("⏱ 时间轴:").strong());

                let presets = [
                    ("3周期", 3.0 * self.ms_per_cycle),
                    ("10周期", 10.0 * self.ms_per_cycle),
                    ("20周期", 20.0 * self.ms_per_cycle),
                    ("35周期", 35.0 * self.ms_per_cycle),
                    ("50周期", 50.0 * self.ms_per_cycle),
                    ("100周期", 100.0 * self.ms_per_cycle),
                    ("200周期", 200.0 * self.ms_per_cycle),
                    ("500周期", 500.0 * self.ms_per_cycle),
                    ("1000周期", 1000.0 * self.ms_per_cycle),
                    ("2000周期", 2000.0 * self.ms_per_cycle),
                ];

                for (i, (lbl, w)) in presets.iter().enumerate() {
                    if ui
                        .selectable_label(self.selected_x_range_preset == Some(i), *lbl)
                        .clicked()
                    {
                        self.display_width_ms = *w;
                        self.should_set_plot_x_bounds = true;
                        self.selected_x_range_preset = Some(i);
                    }
                }

                ui.separator();
                if ui
                    .checkbox(&mut self.config.keep_lod, "💾 保留LOD")
                    .on_hover_text("保留本地分级投影文件，加速下次打开。")
                    .changed()
                {
                    let _ = self.config.save();
                }
            });

            ui.add_space(3.0);
            ui.separator();

            // --- Row 3: Amplitude & Measurement ---
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("↕ 垂直轴:").strong());

                let y_vals = [
                    10.0, 50.0, 100.0, 500.0, 1000.0, 2000.0, 3500.0, 5000.0, 6000.0, 8000.0,
                    10000.0, 20000.0, 50000.0,
                ];
                for &v in &y_vals {
                    let txt = if v >= 1000.0 {
                        format!("±{:.0}k", v / 1000.0)
                    } else {
                        format!("±{:.0}", v)
                    };
                    if ui
                        .selectable_label(self.y_range_mode == YRangeMode::Fixed(v), txt)
                        .clicked()
                    {
                        self.y_range_mode = YRangeMode::Fixed(v);
                        self.config.default_y_range = YRangeMode::Fixed(v);
                        self.should_set_plot_x_bounds = true;
                        let _ = self.config.save();
                    }
                }

                ui.separator();
                if ui.button("✨ 自动缩放Y").clicked() {
                    self.auto_scale_y();
                }
                ui.separator();
                ui.checkbox(&mut self.show_markers, "🔖 标记");
                if !self.markers.is_empty() && ui.button("🗑 清空标记").clicked() {
                    self.markers.clear();
                }
                ui.separator();
                ui.label("📏 测量:");
                if ui.checkbox(&mut self.show_cursors, "启用").changed()
                    && self.show_cursors
                    && self.cursor_a.is_none()
                {
                    let c = self.scroll_offset + self.display_width_ms * 0.5;
                    let s = self.display_width_ms * 0.1;
                    self.cursor_a = Some(c - s);
                    self.cursor_b = Some(c + s);
                    if self.measurement_source.is_none() {
                        self.measurement_source = self.selected_channels.iter().next().cloned();
                    }
                }

                if self.show_cursors {
                    egui::ComboBox::from_id_salt("measure_src")
                        .selected_text(self.measurement_source.as_deref().unwrap_or("源"))
                        .width(100.0)
                        .show_ui(ui, |ui| {
                            for n in &self.selected_channels {
                                ui.selectable_value(
                                    &mut self.measurement_source,
                                    Some(n.clone()),
                                    n,
                                );
                            }
                        });
                }

                // (Navigation buttons removed by user request)
            });
        });
    }
}
