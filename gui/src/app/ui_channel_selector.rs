use super::WaveformApp;
use eframe::egui;

impl WaveformApp {
    pub fn render_channel_selector(&mut self, ctx: &egui::Context) {
        let mut selector_open = self.show_channel_selector;
        if !selector_open {
            return;
        }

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
                        if ui.button("重置").clicked() {
                            self.channel_filter.clear();
                        }
                    });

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
                                self.render_channel_group_single_col(&mut cols[0], "A 相", |n| {
                                    n.contains("A相")
                                });
                                self.render_channel_group_single_col(&mut cols[1], "B 相", |n| {
                                    n.contains("B相")
                                });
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
