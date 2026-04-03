use super::WaveformApp;
use crate::types::LoadingState;
use eframe::egui;
use egui::Color32;

impl WaveformApp {
    pub fn render_panels(&mut self, ctx: &egui::Context) {
        // --- 测量结果窗 (只有在启用光标时显示) ---
        if self.show_cursors
            && let (Some(ta), Some(tb)) = (self.cursor_a, self.cursor_b)
        {
            let is_dark = ctx.global_style().visuals.dark_mode;
            let bg_color = if is_dark {
                egui::Color32::from_rgba_unmultiplied(30, 30, 30, 180)
            } else {
                egui::Color32::from_rgba_unmultiplied(240, 240, 240, 150)
            };

            egui::Window::new("📏 测量结果")
                .default_size([50.0, 50.0])
                .default_pos([100.0, 300.0])
                .frame(
                    egui::Frame::window(ctx.global_style().as_ref())
                        .fill(bg_color)
                        .corner_radius(10.0)
                        .shadow(egui::Shadow::NONE),
                )
                .show(ctx, |ui| {
                    let dt = (tb - ta).abs();
                    let freq = if dt > 0.0 { 1000.0 / dt } else { 0.0 };
                    egui::Grid::new("m_t").spacing([15.0, 4.0]).show(ui, |ui| {
                        ui.label("Time A:");
                        ui.monospace(format!("{:.3} ms", ta));
                        ui.end_row();
                        ui.label("Time B:");
                        ui.monospace(format!("{:.3} ms", tb));
                        ui.end_row();
                        ui.label("ΔTime:");
                        ui.strong(format!("{:.1} ms", dt));
                        ui.end_row();
                        ui.label("Freq:");
                        ui.strong(format!("{:.2} Hz", freq));
                        ui.end_row();
                    });
                    ui.separator();
                    if let Some(src) = &self.measurement_source {
                        if let (Some(va), Some(vb)) = (
                            self.get_raw_value_at_time(src, ta),
                            self.get_raw_value_at_time(src, tb),
                        ) {
                            let dv = vb - va;
                            let color = self.get_channel_color(src);
                            ui.colored_label(color, format!("源: {}", src));
                            egui::Grid::new("m_v").show(ui, |ui| {
                                ui.label("Val A:");
                                ui.monospace(format!("{:.0}", va));
                                ui.end_row();
                                ui.label("Val B:");
                                ui.monospace(format!("{:.0}", vb));
                                ui.end_row();
                                ui.label("ΔVal:");
                                ui.strong(format!("{:.0}", dv));
                                ui.end_row();
                            });
                        } else {
                            ui.label("N/A");
                        }
                    } else {
                        ui.label("选源");
                    }
                });
        }

        // ---  通道颜色设置 ---
        if self.show_color_settings {
            let is_dark = ctx.global_style().visuals.dark_mode;
            let bg_color = if is_dark {
                egui::Color32::from_rgba_unmultiplied(30, 30, 30, 180)
            } else {
                egui::Color32::from_rgba_unmultiplied(240, 240, 240, 150)
            };

            egui::Window::new("🎨 通道颜色设置")
                .default_pos([1200.0, 700.0])
                .default_size([350.0, 250.0])
                .vscroll(true)
                .open(&mut self.show_color_settings)
                .frame(
                    egui::Frame::window(ctx.global_style().as_ref())
                        .fill(bg_color)
                        .corner_radius(10.0)
                        .shadow(egui::Shadow::NONE),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("点击色块修改颜色");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("↺ 重置").clicked() {
                                for (name, color) in self.channel_colors.iter_mut() {
                                    *color = crate::helpers::generate_default_color(name);
                                }
                            }
                        });
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.columns(3, |cols| {
                            cols[0].vertical(|ui| {
                                ui.heading("A 相");
                                ui.separator();
                                for name in &self.channel_names {
                                    if name.contains("A相")
                                        && let Some(color) = self.channel_colors.get_mut(name)
                                    {
                                        ui.horizontal(|ui| {
                                            ui.color_edit_button_srgba(color);
                                            ui.label(name);
                                        });
                                    }
                                }
                            });
                            cols[1].vertical(|ui| {
                                ui.heading("B 相");
                                ui.separator();
                                for name in &self.channel_names {
                                    if name.contains("B相")
                                        && let Some(color) = self.channel_colors.get_mut(name)
                                    {
                                        ui.horizontal(|ui| {
                                            ui.color_edit_button_srgba(color);
                                            ui.label(name);
                                        });
                                    }
                                }
                            });
                            cols[2].vertical(|ui| {
                                ui.heading("C 相 / 其他");
                                ui.separator();
                                for name in &self.channel_names {
                                    if (name.contains("C相")
                                        || (!name.contains("A相") && !name.contains("B相")))
                                        && let Some(color) = self.channel_colors.get_mut(name)
                                    {
                                        ui.horizontal(|ui| {
                                            ui.color_edit_button_srgba(color);
                                            ui.label(name);
                                        });
                                    }
                                }
                            });
                        });
                    });
                });
        }

        // ---  通道选择器 ---
        let mut selector_open = self.show_channel_selector;
        if selector_open {
            let is_dark = ctx.global_style().visuals.dark_mode;
            let bg_color = if is_dark {
                egui::Color32::from_rgba_unmultiplied(20, 20, 20, 200)
            } else {
                egui::Color32::from_rgba_unmultiplied(240, 240, 240, 180)
            };

            egui::Window::new("📺 通道选择")
                .default_pos([100.0, 400.0])
                .default_size([490.0, 300.0])
                .vscroll(true)
                .open(&mut selector_open)
                .frame(
                    egui::Frame::window(ctx.global_style().as_ref())
                        .fill(bg_color)
                        .corner_radius(10.0)
                        .shadow(egui::Shadow::NONE),
                )
                .show(ctx, |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            // ui.label("🔍 搜索:");
                            // ui.text_edit_singleline(&mut self.channel_filter);
                            if ui.button("重置").clicked() {
                                self.channel_filter.clear();
                            }
                        });

                        // ui.add_space(5.0);

                        ui.horizontal(|ui| {
                            if ui.button("☑ 全选").clicked() {
                                if self.channel_filter.is_empty() {
                                    self.selected_channels =
                                        self.channel_names.iter().cloned().collect();
                                } else {
                                    let filter = self.channel_filter.to_lowercase();
                                    for n in &self.channel_names {
                                        if n.to_lowercase().contains(&filter) {
                                            self.selected_channels.insert(n.clone());
                                        }
                                    }
                                }
                                self.auto_scale_y();
                            }
                            if ui.button("🗑 清空").clicked() {
                                if self.channel_filter.is_empty() {
                                    self.selected_channels.clear();
                                } else {
                                    let filter = self.channel_filter.to_lowercase();
                                    self.selected_channels
                                        .retain(|n| !n.to_lowercase().contains(&filter));
                                }
                            }
                            if ui.button("🌓 反选").clicked() {
                                let filter = self.channel_filter.to_lowercase();
                                for n in &self.channel_names {
                                    if n.to_lowercase().contains(&filter) {
                                        if self.selected_channels.contains(n) {
                                            self.selected_channels.remove(n);
                                        } else {
                                            self.selected_channels.insert(n.clone());
                                        }
                                    }
                                }
                                self.auto_scale_y();
                            }
                        });
                    });

                    ui.separator();

                    let filter = self.channel_filter.to_lowercase();
                    egui::ScrollArea::vertical()
                        .id_salt("ch_scroll")
                        .show(ui, |ui| {
                            if filter.is_empty() {
                                ui.columns(3, |cols| {
                                    self.render_channel_group_single_col(
                                        &mut cols[0],
                                        "A 相",
                                        |n| n.contains("A相"),
                                    );
                                    self.render_channel_group_single_col(
                                        &mut cols[1],
                                        "B 相",
                                        |n| n.contains("B相"),
                                    );
                                    self.render_channel_group_single_col(
                                        &mut cols[2],
                                        "C 相 / 其他",
                                        |n| {
                                            n.contains("C相")
                                                || (!n.contains("A相") && !n.contains("B相"))
                                        },
                                    );
                                });
                            } else {
                                egui::Grid::new("ch_grid_filtered")
                                    .num_columns(3)
                                    .spacing([30.0, 10.0])
                                    .show(ui, |ui| {
                                        let mut col_count = 0;
                                        for name in &self.channel_names {
                                            if name.to_lowercase().contains(&filter) {
                                                let mut is_selected =
                                                    self.selected_channels.contains(name);
                                                if ui.checkbox(&mut is_selected, name).changed() {
                                                    if is_selected {
                                                        self.selected_channels.insert(name.clone());
                                                    } else {
                                                        self.selected_channels.remove(name);
                                                    }
                                                }
                                                col_count += 1;
                                                if col_count % 3 == 0 {
                                                    ui.end_row();
                                                }
                                            }
                                        }
                                    });
                            }
                        });

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "已选 {} / {} 通道",
                            self.selected_channels.len(),
                            self.channel_names.len()
                        ));
                        if ui.button("确定").clicked() {
                            self.show_channel_selector = false;
                            self.auto_scale_y();
                        }
                    });
                });
            self.show_channel_selector = selector_open;
        }

        // --- FFT 分析设置 ---
        let mut fft_open = self.show_fft_setup;
        if fft_open {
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
                    // Use locals to avoid borrowing self mutably inside UI closure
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

                    // 3-column grouping like 通道选择
                    egui::ScrollArea::vertical()
                        .id_salt("fft_ch_scroll")
                        .show(ui, |ui| {
                            ui.columns(3, |cols| {
                                cols[0].vertical(|ui| {
                                    ui.heading("A 相");
                                    ui.separator();
                                    for name in &self.channel_names {
                                        if name.contains("A相") {
                                            let mut checked = local_selected.contains(name);
                                            if ui.checkbox(&mut checked, name).changed() {
                                                if checked {
                                                    if local_selected.len() < 3 {
                                                        local_selected.push(name.clone());
                                                    } else {
                                                        local_overflow = true;
                                                    }
                                                } else {
                                                    local_selected.retain(|n| n != name);
                                                }
                                            }
                                        }
                                    }
                                });

                                cols[1].vertical(|ui| {
                                    ui.heading("B 相");
                                    ui.separator();
                                    for name in &self.channel_names {
                                        if name.contains("B相") {
                                            let mut checked = local_selected.contains(name);
                                            if ui.checkbox(&mut checked, name).changed() {
                                                if checked {
                                                    if local_selected.len() < 3 {
                                                        local_selected.push(name.clone());
                                                    } else {
                                                        local_overflow = true;
                                                    }
                                                } else {
                                                    local_selected.retain(|n| n != name);
                                                }
                                            }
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
                                            let mut checked = local_selected.contains(name);
                                            if ui.checkbox(&mut checked, name).changed() {
                                                if checked {
                                                    if local_selected.len() < 3 {
                                                        local_selected.push(name.clone());
                                                    } else {
                                                        local_overflow = true;
                                                    }
                                                } else {
                                                    local_selected.retain(|n| n != name);
                                                }
                                            }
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

                    // commit and act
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
                        if let Err(e) =
                            self.compute_fft(&channels, start, end, self.fft_window_hann)
                        {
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

        // --- FFT 结果窗口 ---
        let mut fft_win = self.show_fft_window;
        if fft_win {
            if let Some(res) = &self.fft_results {
                // clone out data we need to display after the UI closure to avoid borrow conflicts
                let local_res = res.clone();
                let mut clear_requested = false;
                // copy UI toggles into locals so we can use them inside the closure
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
                                // display mode selector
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

                            // Plot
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
                                    // prepare points according to display mode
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

                                    // peak annotation
                                    if self.fft_show_peaks {
                                        let peak_y = match self.fft_display_mode {
                                            crate::types::FftDisplayMode::Linear => t.peak_mag,
                                            crate::types::FftDisplayMode::Db => {
                                                20.0 * t.peak_mag.log10().max(f64::NEG_INFINITY)
                                            }
                                        };
                                        plot_ui.points(
                                            egui_plot::Points::new(
                                                "pt",
                                                vec![[t.peak_freq, peak_y]],
                                            )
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

                // handle clear after window closure
                if clear_requested {
                    self.fft_results = None;
                    self.show_fft_window = false;
                }
            }
            self.show_fft_window = fft_win;
        }

        // --- 加载进度条 Overlay ---
        if let LoadingState::Loading(prog) = &self.loading_state {
            let is_dark = ctx.global_style().visuals.dark_mode;
            let bg_color = if is_dark {
                egui::Color32::from_rgba_unmultiplied(30, 30, 30, 220)
            } else {
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 200)
            };

            egui::Window::new("正在加载数据")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .frame(
                    egui::Frame::window(ctx.global_style().as_ref())
                        .fill(bg_color)
                        .corner_radius(16.0)
                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_white_alpha(30)))
                        .shadow(egui::Shadow::NONE),
                )
                .show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(15.0);
                        ui.heading(egui::RichText::new("数据处理中").strong().size(18.0));
                        ui.add_space(8.0);

                        // add FFT hotkey help line
                        // ui.label(egui::RichText::new("Alt + 右键: 打开 FFT 分析（基于 A/B 光标或当前视图）").small());
                        // ui.add_space(6.0);

                        // Professional Blue/Teal progress bar
                        let accent_blue = egui::Color32::from_rgb(0, 120, 215);
                        ui.add(
                            egui::ProgressBar::new(prog.percentage)
                                // .text(format!("{:.1}%", prog.percentage * 100.0))
                                .show_percentage()
                                .fill(accent_blue)
                                .corner_radius(8.0),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(&prog.message)
                                .small()
                                .color(egui::Color32::from_gray(120)),
                        );
                        ui.add_space(15.0);
                    });
                });
            ctx.request_repaint();
        }

        // --- ❓ 帮助页面 ---
        if self.show_help {
            let is_dark = ctx.global_style().visuals.dark_mode;
            let bg_color = if is_dark {
                egui::Color32::from_rgba_unmultiplied(30, 30, 30, 240)
            } else {
                egui::Color32::from_rgba_unmultiplied(250, 250, 250, 240)
            };

            let mut is_open = self.show_help;
            let mut close_requested = false;
            egui::Window::new("❓ 使用帮助")
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .default_size([450.0, 550.0])
                .resizable(false)
                .collapsible(false)
                .open(&mut is_open)
                .frame(
                    egui::Frame::window(ctx.global_style().as_ref())
                        .fill(bg_color)
                        .corner_radius(12.0)
                        .shadow(egui::Shadow::NONE),
                )
                .show(ctx, |ui| {
                    ui.vertical(|ui| {
                        ui.heading(egui::RichText::new("快捷操作").strong().color(egui::Color32::from_rgb(0, 150, 255)));
                        ui.add_space(8.0);
                        egui::Frame::new()
                            .fill(if is_dark { egui::Color32::from_gray(40) } else { egui::Color32::from_gray(235) })
                            .corner_radius(5.0)
                            .inner_margin(8.0)
                            .show(ui, |ui| {
                                egui::Grid::new("help_shortcuts").spacing([30.0, 10.0]).show(ui, |ui| {
                                    ui.label(egui::RichText::new("鼠标左键拖拽").strong()); ui.label("平移波形图"); ui.end_row();
                                    ui.label(egui::RichText::new("鼠标右键框选").strong()); ui.label("局部放大（Zoom In）"); ui.end_row();
                                    ui.label(egui::RichText::new("键盘Shift + 滚轮").strong()); ui.label("水平缩放（时间轴）"); ui.end_row();
                                    ui.label(egui::RichText::new("键盘Ctrl + 滚轮").strong()); ui.label("垂直缩放（幅值）"); ui.end_row();
                                    ui.label(egui::RichText::new("键盘Shift + 左键").strong().color(egui::Color32::from_rgb(255, 100, 255))); ui.label("设置 A 测量线位置"); ui.end_row();
                                    ui.label(egui::RichText::new("键盘Shift + 右键").strong().color(egui::Color32::from_rgb(100, 150, 255))); ui.label("设置 B 测量线位置"); ui.end_row();
                                    ui.label(egui::RichText::new("鼠标双击").strong().color(egui::Color32::from_rgb(0, 200, 255))); ui.label("快速重置/查看全景"); ui.end_row();
                                    ui.label(egui::RichText::new("Ctrl + 左键点击").strong().color(egui::Color32::ORANGE)); ui.label("在当前位置添加标记标签"); ui.end_row();
                                });
                            });

                        ui.add_space(20.0);
                        ui.heading(egui::RichText::new("🛠️功能说明").strong().color(egui::Color32::from_rgb(0, 150, 255)));
                        ui.add_space(8.0);

                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing.y = 10.0;
                            ui.label(egui::RichText::new("📂 打开数据").strong());
                            ui.label("  支持 .csv 和 .tdms 格式。TDMS 会自动转换为 CSV 并在同级目录生成。");
                            // ui.label(egui::RichText::new("⚡ LOD 索引").strong());
                            // ui.label("  选项是否清理.lod 索引文件,其以保证极速预览。");
                            ui.label(egui::RichText::new("📏 测量工具").strong());
                            ui.label("  启用光标后，窗口会显示 A/B 点位的时间、幅值差及频率计算。");

                            ui.label(egui::RichText::new("🔖 标记工具").strong());
                            ui.label("  开启标记后，Ctrl+点击波形可添加标签，支持自定义备注文字。");
                        });
                        ui.add_space(25.0);
                        ui.vertical_centered(|ui| {
                             if ui.button(egui::RichText::new(" 关闭 ").size(16.0)).clicked() {
                                 close_requested = true;
                             }
                        });
                        ui.add_space(25.0);
                          ui.label(egui::RichText::new("Made By 413").color(Color32::GRAY).strong());
                    });
                });
            if close_requested {
                is_open = false;
            }
            self.show_help = is_open;
        }

        // --- 🔖 标记编辑窗 ---
        if let Some(idx) = self.editing_marker_idx {
            if idx < self.markers.len() {
                let mut is_open = true;
                let is_dark = ctx.global_style().visuals.dark_mode;
                let bg_color = if is_dark {
                    egui::Color32::from_rgba_unmultiplied(30, 30, 30, 240)
                } else {
                    egui::Color32::from_rgba_unmultiplied(250, 250, 250, 240)
                };

                egui::Window::new("🔖 编辑标记")
                    .resizable(false)
                    .collapsible(false)
                    .open(&mut is_open)
                    .default_pos([500.0, 400.0])
                    .default_size([220.0, 180.0])
                    .frame(
                        egui::Frame::window(ctx.global_style().as_ref())
                            .fill(bg_color)
                            .corner_radius(8.0)
                            .shadow(egui::Shadow::NONE),
                    )
                    .show(ctx, |ui| {
                        let mut delete_requested = false;

                        if let Some(marker) = self.markers.get_mut(idx) {
                            let m_color = egui::Color32::from_rgba_premultiplied(
                                marker.color[0],
                                marker.color[1],
                                marker.color[2],
                                marker.color[3],
                            );

                            ui.vertical(|ui| {
                                // High-visibility coordinate display
                                ui.group(|ui| {
                                    ui.vertical_centered(|ui| {
                                        ui.label(
                                            egui::RichText::new(format!("{:.3} ms", marker.time))
                                                .size(15.0)
                                                .color(egui::Color32::GRAY),
                                        );

                                        ui.add_space(2.0);

                                        ui.label(
                                            egui::RichText::new(format!("{:.1} V", marker.value))
                                                .size(22.0)
                                                .color(m_color) // Use marker color for value
                                                .strong(),
                                        );
                                    });
                                });

                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(8.0);
                                ui.label("备注内容:");
                                let re = ui.text_edit_singleline(&mut marker.text);
                                re.request_focus();

                                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    self.editing_marker_idx = None;
                                }

                                ui.add_space(5.0);
                                ui.horizontal(|ui| {
                                    ui.label("标记颜色:");
                                    ui.color_edit_button_srgba_unmultiplied(&mut marker.color);
                                });

                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    if ui.button("确定").clicked() {
                                        self.editing_marker_idx = None;
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .button(
                                                    egui::RichText::new("删除标记")
                                                        .color(egui::Color32::RED),
                                                )
                                                .clicked()
                                            {
                                                delete_requested = true;
                                            }
                                        },
                                    );
                                });
                            });
                        }

                        if delete_requested {
                            self.markers.remove(idx);
                            self.editing_marker_idx = None;
                        }
                    });
                if !is_open {
                    self.editing_marker_idx = None;
                }
            } else {
                self.editing_marker_idx = None;
            }
        }
    }

    fn render_channel_group_single_col<F>(&mut self, ui: &mut egui::Ui, title: &str, filter: F)
    where
        F: Fn(&str) -> bool,
    {
        ui.vertical(|ui| {
            ui.heading(title);
            ui.separator();
            for name in &self.channel_names {
                if filter(name) {
                    let mut is_selected = self.selected_channels.contains(name);
                    if ui.checkbox(&mut is_selected, name).changed() {
                        if is_selected {
                            self.selected_channels.insert(name.clone());
                        } else {
                            self.selected_channels.remove(name);
                        }
                    }
                }
            }
        });
    }
}
