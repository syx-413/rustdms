use super::WaveformApp;
use crate::types::LoadingState;
use eframe::egui;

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
        self.render_channel_selector(ctx);
        self.render_fft_panels(ctx);
        self.render_help_panel(ctx);
        self.render_marker_editor(ctx);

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
    }
}
