use super::WaveformApp;
use eframe::egui;
use egui::Color32;

impl WaveformApp {
    pub fn render_help_panel(&mut self, ctx: &egui::Context) {
        if !self.show_help {
            return;
        }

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
                    ui.heading(
                        egui::RichText::new("快捷操作")
                            .strong()
                            .color(egui::Color32::from_rgb(0, 150, 255)),
                    );
                    ui.add_space(8.0);
                    egui::Frame::new()
                        .fill(if is_dark {
                            egui::Color32::from_gray(40)
                        } else {
                            egui::Color32::from_gray(235)
                        })
                        .corner_radius(5.0)
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            egui::Grid::new("help_shortcuts")
                                .spacing([30.0, 10.0])
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new("鼠标左键拖拽").strong());
                                    ui.label("平移波形图");
                                    ui.end_row();
                                    ui.label(egui::RichText::new("鼠标右键框选").strong());
                                    ui.label("局部放大（Zoom In）");
                                    ui.end_row();
                                    ui.label(egui::RichText::new("键盘Shift + 滚轮").strong());
                                    ui.label("水平缩放（时间轴）");
                                    ui.end_row();
                                    ui.label(egui::RichText::new("键盘Ctrl + 滚轮").strong());
                                    ui.label("垂直缩放（幅值）");
                                    ui.end_row();
                                    ui.label(
                                        egui::RichText::new("键盘Shift + 左键")
                                            .strong()
                                            .color(egui::Color32::from_rgb(255, 100, 255)),
                                    );
                                    ui.label("设置 A 测量线位置");
                                    ui.end_row();
                                    ui.label(
                                        egui::RichText::new("键盘Shift + 右键")
                                            .strong()
                                            .color(egui::Color32::from_rgb(100, 150, 255)),
                                    );
                                    ui.label("设置 B 测量线位置");
                                    ui.end_row();
                                    ui.label(
                                        egui::RichText::new("鼠标双击")
                                            .strong()
                                            .color(egui::Color32::from_rgb(0, 200, 255)),
                                    );
                                    ui.label("快速重置/查看全景");
                                    ui.end_row();
                                    ui.label(
                                        egui::RichText::new("Ctrl + 左键点击")
                                            .strong()
                                            .color(egui::Color32::ORANGE),
                                    );
                                    ui.label("在当前位置添加标记标签");
                                    ui.end_row();
                                });
                        });

                    ui.add_space(20.0);
                    ui.heading(
                        egui::RichText::new("🛠️功能说明")
                            .strong()
                            .color(egui::Color32::from_rgb(0, 150, 255)),
                    );
                    ui.add_space(8.0);

                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        ui.label(egui::RichText::new("📂 打开数据").strong());
                        ui.label(
                            "  支持 .csv 和 .tdms 格式。TDMS 会自动转换为 CSV 并在同级目录生成。",
                        );
                        ui.label(egui::RichText::new("📏 测量工具").strong());
                        ui.label("  启用光标后，窗口会显示 A/B 点位的时间、幅值差及频率计算。");
                        ui.label(egui::RichText::new("🔖 标记工具").strong());
                        ui.label("  开启标记后，Ctrl+点击波形可添加标签，支持自定义备注文字。");
                    });
                    ui.add_space(25.0);
                    ui.vertical_centered(|ui| {
                        if ui
                            .button(egui::RichText::new(" 关闭 ").size(16.0))
                            .clicked()
                        {
                            close_requested = true;
                        }
                    });
                    ui.add_space(25.0);
                    ui.label(
                        egui::RichText::new("Made By 413")
                            .color(Color32::GRAY)
                            .strong(),
                    );
                });
            });
        if close_requested {
            is_open = false;
        }
        self.show_help = is_open;
    }
}
