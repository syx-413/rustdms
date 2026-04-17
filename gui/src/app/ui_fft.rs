use super::WaveformApp;
use eframe::egui;

impl WaveformApp {
    pub fn render_fft_panels(&mut self, ctx: &egui::Context) {
        self.render_fft_setup(ctx);
        self.render_fft_results(ctx);
    }

    fn render_fft_setup(&mut self, ctx: &egui::Context) {
        let mut fft_open = self.show_fft_setup;
        if !fft_open {
            return;
        }

        let is_dark = ctx.global_style().visuals.dark_mode;
        let bg_color = if is_dark {
            egui::Color32::from_rgba_unmultiplied(20, 20, 20, 200)
        } else {
            egui::Color32::from_rgba_unmultiplied(240, 240, 240, 180)
        };

        egui::Window::new(" FFT 分析")
            .default_pos([100.0, 400.0])
            .default_size([490.0, 300.0])
            .vscroll(true)
            .open(&mut fft_open)
            .frame(
                egui::Frame::window(ctx.global_style().as_ref())
                    .fill(bg_color)
                    .corner_radius(10.0)
                    .shadow(egui::Shadow::NONE),
            )
            .show(ctx, |ui| {
                let mut local_overflow = false;
                let mut local_request_fft = false;
                let mut local_selected = self.fft_selected_channels.clone();

                ui.horizontal(|ui| {
                    if ui.button("☑ 全选").clicked() {
                        for n in &self.channel_names {
                            if local_selected.len() >= 3 {
                                break;
                            }
                            if !local_selected.contains(n) {
                                local_selected.push(n.clone());
                            }
                        }
                    }
                    if ui.button("🗑 清空").clicked() {
                        local_selected.clear();
                    }
                    if ui.button("🌓 反选").clicked() {
                        for n in &self.channel_names {
                            if local_selected.contains(n) {
                                local_selected.retain(|x| x != n);
                            } else if local_selected.len() < 3 {
                                local_selected.push(n.clone());
                            } else {
                                local_overflow = true;
                            }
                        }
                    }
                });

                ui.separator();

                egui::ScrollArea::vertical()
                    .id_salt("fft_ch_scroll")
                    .show(ui, |ui| {
                        ui.columns(3, |cols| {
                            cols[0].vertical(|ui| {
                                ui.heading("A 相");
                                ui.separator();
                                for name in &self.channel_names {
                                    if name.contains("A相") {
                                        self.render_fft_channel_checkbox(
                                            ui,
                                            name,
                                            &mut local_selected,
                                            &mut local_overflow,
                                        );
                                    }
                                }
                            });

                            cols[1].vertical(|ui| {
                                ui.heading("B 相");
                                ui.separator();
                                for name in &self.channel_names {
                                    if name.contains("B相") {
                                        self.render_fft_channel_checkbox(
                                            ui,
                                            name,
                                            &mut local_selected,
                                            &mut local_overflow,
                                        );
                                    }
                                }
                            });

                            cols[2].vertical(|ui| {
                                ui.heading("C 相 / 其他");
                                ui.separator();
                                for name in &self.channel_names {
                                    if name.contains("C相")
                                        || (!name.contains("A相") && !name.contains("B相"))
                                    {
                                        self.render_fft_channel_checkbox(
                                            ui,
                                            name,
                                            &mut local_selected,
                                            &mut local_overflow,
                                        );
                                    }
                                }
                            });
                        });
                    });

                ui.separator();

                ui.horizontal(|ui| {
                    ui.label("起始时间 (ms):");
                    let mut s = self.fft_start_ms.unwrap_or(0.0);
                    if ui.add(egui::DragValue::new(&mut s)).changed() {
                        self.fft_start_ms = Some(s);
                    }
                    ui.label("结束时间 (ms):");
                    let mut e = self.fft_end_ms.unwrap_or(self.display_width_ms);
                    if ui.add(egui::DragValue::new(&mut e)).changed() {
                        self.fft_end_ms = Some(e);
                    }
                });

                ui.horizontal(|ui| {
                    ui.label("窗口函数:");
                    egui::ComboBox::from_id_salt("fft_window_type")
                        .selected_text(self.fft_window_type.label())
                        .show_ui(ui, |ui| {
                            for window_type in [
                                crate::types::FftWindowType::Rectangular,
                                crate::types::FftWindowType::Hann,
                                crate::types::FftWindowType::Hamming,
                                crate::types::FftWindowType::Blackman,
                            ] {
                                ui.selectable_value(
                                    &mut self.fft_window_type,
                                    window_type,
                                    window_type.label(),
                                );
                            }
                        });
                });

                ui.horizontal(|ui| {
                    if ui.button("确定").clicked() {
                        local_request_fft = true;
                    }
                    if ui.button("取消").clicked() {
                        self.show_fft_setup = false;
                    }
                });

                self.fft_selected_channels = local_selected;
                if local_overflow {
                    self.show_toast(
                        "最多选择 3 个通道".to_string(),
                        crate::toast::ToastNotificationType::Warning,
                        3.0,
                    );
                }
                if local_request_fft {
                    let start = self.fft_start_ms.unwrap_or(self.scroll_offset);
                    let end = self
                        .fft_end_ms
                        .unwrap_or(self.scroll_offset + self.display_width_ms);
                    let channels = self.fft_selected_channels.clone();
                    if let Err(e) = self.compute_fft(&channels, start, end, self.fft_window_type) {
                        self.show_toast(
                            format!("FFT 失败: {}", e),
                            crate::toast::ToastNotificationType::Error,
                            10.0,
                        );
                    } else {
                        self.show_fft_setup = false;
                    }
                }
            });
        self.show_fft_setup = fft_open;
    }

    fn render_fft_results(&mut self, ctx: &egui::Context) {
        let mut fft_win = self.show_fft_window;
        if !fft_win {
            return;
        }

        if let Some(res) = &self.fft_results {
            let local_res = res.clone();
            let mut clear_requested = false;
            let local_mode = self.fft_display_mode;
            egui::Window::new("🧾 FFT 结果")
                .default_pos([240.0, 220.0])
                .default_size([600.0, 460.0])
                .open(&mut fft_win)
                .show(ctx, |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            if ui.button("清除结果").clicked() {
                                clear_requested = true;
                            }
                            ui.separator();
                            ui.label("显示:");
                            if ui
                                .selectable_label(
                                    matches!(local_mode, crate::types::FftDisplayMode::Linear),
                                    "线性 (V)",
                                )
                                .clicked()
                            {
                                self.fft_display_mode = crate::types::FftDisplayMode::Linear;
                            }
                            if ui
                                .selectable_label(
                                    matches!(local_mode, crate::types::FftDisplayMode::Db),
                                    "dB",
                                )
                                .clicked()
                            {
                                self.fft_display_mode = crate::types::FftDisplayMode::Db;
                            }
                            ui.checkbox(&mut self.fft_show_peaks, "显示峰值");
                        });

                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label("频率范围 (Hz):");
                            ui.add(
                                egui::DragValue::new(&mut self.fft_freq_min_hz)
                                    .speed(1.0)
                                    .range(0.0..=f64::INFINITY),
                            );
                            ui.label("~");
                            ui.add(
                                egui::DragValue::new(&mut self.fft_freq_max_hz)
                                    .speed(10.0)
                                    .range(0.0..=f64::INFINITY),
                            );
                            if ui.button("重置到 0~2500").clicked() {
                                self.fft_freq_min_hz = 0.0;
                                self.fft_freq_max_hz = 2500.0;
                            }
                        });
                        if self.fft_freq_max_hz < self.fft_freq_min_hz {
                            std::mem::swap(&mut self.fft_freq_min_hz, &mut self.fft_freq_max_hz);
                        }

                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("窗口: {}", local_res.window_type.label()));
                            ui.separator();
                            ui.label(format!("采样率: {:.3} Hz", local_res.sample_rate_hz));
                            ui.separator();
                            ui.label(format!("NFFT: {}", local_res.nfft));
                            ui.separator();
                            ui.label(format!("分辨率: {:.6} Hz", local_res.resolution_hz));
                            ui.separator();
                            ui.label(format!(
                                "区间: {:.3} ms - {:.3} ms",
                                local_res.start_ms, local_res.end_ms
                            ));
                        });

                        let unit_label = match self.fft_display_mode {
                            crate::types::FftDisplayMode::Linear => "幅度单位：电压 (V)",
                            crate::types::FftDisplayMode::Db => "幅度单位：dB",
                        };
                        ui.label(egui::RichText::new(unit_label).small());

                        let plot = egui_plot::Plot::new("fft_plot")
                            .height(240.0)
                            .show_axes([true, true])
                            .legend(egui_plot::Legend::default());
                        plot.show(ui, |plot_ui| {
                            let freq_min = self.fft_freq_min_hz.max(0.0);
                            let nyquist = local_res.freqs.last().copied().unwrap_or(freq_min);
                            let freq_max = self.fft_freq_max_hz.max(freq_min).min(nyquist);

                            for t in &local_res.traces {
                                let pts: Vec<[f64; 2]> = local_res
                                    .freqs
                                    .iter()
                                    .cloned()
                                    .zip(t.mags.iter().cloned())
                                    .filter(|(f, _)| *f >= freq_min && *f <= freq_max)
                                    .map(|(f, m)| {
                                        let y = match self.fft_display_mode {
                                            crate::types::FftDisplayMode::Linear => m,
                                            crate::types::FftDisplayMode::Db => {
                                                20.0 * m.log10().max(f64::NEG_INFINITY)
                                            }
                                        };
                                        [f, y]
                                    })
                                    .collect();
                                let color = egui::Color32::from_rgba_premultiplied(
                                    t.color[0], t.color[1], t.color[2], t.color[3],
                                );
                                plot_ui.line(
                                    egui_plot::Line::new(
                                        t.name.clone(),
                                        egui_plot::PlotPoints::from(pts),
                                    )
                                    .color(color)
                                    .width(1.5),
                                );

                                if self.fft_show_peaks {
                                    if t.peak_freq < freq_min || t.peak_freq > freq_max {
                                        continue;
                                    }
                                    let peak_y = match self.fft_display_mode {
                                        crate::types::FftDisplayMode::Linear => t.peak_mag,
                                        crate::types::FftDisplayMode::Db => {
                                            20.0 * t.peak_mag.log10().max(f64::NEG_INFINITY)
                                        }
                                    };
                                    plot_ui.points(
                                        egui_plot::Points::new("pt", vec![[t.peak_freq, peak_y]])
                                            .color(color)
                                            .radius(5.0),
                                    );
                                    plot_ui.text(
                                        egui_plot::Text::new(
                                            format!("pk_{}", t.name),
                                            [t.peak_freq, peak_y].into(),
                                            format!("{:.3} Hz\n{:.3}", t.peak_freq, peak_y),
                                        )
                                        .anchor(egui::Align2::CENTER_TOP),
                                    );
                                }
                            }
                        });

                        ui.separator();
                        egui::Grid::new("fft_peak_summary")
                            .num_columns(3)
                            .striped(true)
                            .show(ui, |ui| {
                                ui.strong("通道");
                                ui.strong("主峰");
                                ui.strong("Top Peaks");
                                ui.end_row();

                                for trace in &local_res.traces {
                                    ui.label(egui::RichText::new(&trace.name).small().color(
                                        egui::Color32::from_rgba_premultiplied(
                                            trace.color[0],
                                            trace.color[1],
                                            trace.color[2],
                                            trace.color[3],
                                        ),
                                    ));

                                    let peak_value = match self.fft_display_mode {
                                        crate::types::FftDisplayMode::Linear => trace.peak_mag,
                                        crate::types::FftDisplayMode::Db => {
                                            20.0 * trace.peak_mag.log10().max(f64::NEG_INFINITY)
                                        }
                                    };
                                    if trace.peak_freq >= self.fft_freq_min_hz
                                        && trace.peak_freq <= self.fft_freq_max_hz
                                    {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{:.4} Hz / {:.4}",
                                                trace.peak_freq, peak_value
                                            ))
                                            .small(),
                                        );
                                    } else {
                                        ui.label(egui::RichText::new("显示范围外").small());
                                    }

                                    let top_peaks = trace
                                        .top_peaks
                                        .iter()
                                        .filter(|peak| {
                                            peak.freq >= self.fft_freq_min_hz
                                                && peak.freq <= self.fft_freq_max_hz
                                        })
                                        .map(|peak| {
                                            let value = match self.fft_display_mode {
                                                crate::types::FftDisplayMode::Linear => peak.mag,
                                                crate::types::FftDisplayMode::Db => {
                                                    20.0 * peak.mag.log10().max(f64::NEG_INFINITY)
                                                }
                                            };
                                            format!("{:.3} Hz ({:.3})", peak.freq, value)
                                        })
                                        .collect::<Vec<_>>()
                                        .join(" | ");
                                    ui.label(
                                        egui::RichText::new(if top_peaks.is_empty() {
                                            "无".to_string()
                                        } else {
                                            top_peaks
                                        })
                                        .small(),
                                    );
                                    ui.end_row();
                                }
                            });
                    });
                });

            if clear_requested {
                self.fft_results = None;
                self.show_fft_window = false;
            }
        }
        self.show_fft_window = fft_win;
    }

    fn render_fft_channel_checkbox(
        &self,
        ui: &mut egui::Ui,
        name: &str,
        local_selected: &mut Vec<String>,
        local_overflow: &mut bool,
    ) {
        let mut checked = local_selected.iter().any(|selected| selected == name);
        if ui.checkbox(&mut checked, name).changed() {
            if checked {
                if local_selected.len() < 3 {
                    local_selected.push(name.to_string());
                } else {
                    *local_overflow = true;
                }
            } else {
                local_selected.retain(|n| n != name);
            }
        }
    }
}
