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

                ui.checkbox(&mut self.fft_window_hann, "使用 Hann 窗口");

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
                    if let Err(e) = self.compute_fft(&channels, start, end, self.fft_window_hann) {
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
                            for t in &local_res.traces {
                                let pts: Vec<[f64; 2]> = local_res
                                    .freqs
                                    .iter()
                                    .cloned()
                                    .zip(t.mags.iter().cloned())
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
