use super::WaveformApp;
use eframe::egui;

impl WaveformApp {
    pub fn render_marker_editor(&mut self, ctx: &egui::Context) {
        let Some(idx) = self.editing_marker_idx else {
            return;
        };

        if idx >= self.markers.len() {
            self.editing_marker_idx = None;
            return;
        }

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
                                        .color(m_color)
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
    }
}
