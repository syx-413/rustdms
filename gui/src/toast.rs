use eframe::egui;
use std::time::{Duration, Instant};
#[allow(dead_code)]
#[derive(Debug, Default)]
pub struct ToastNotification {
    message: String,
    dialog_type: ToastNotificationType,
    display_until: Option<Instant>,
    duration_seconds: f32,
}

#[derive(Debug, PartialEq, Eq, Default)]
pub enum ToastNotificationType {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

impl ToastNotification {
    pub fn default() -> Self {
        Self {
            message: String::new(),
            dialog_type: ToastNotificationType::Info,
            display_until: None,
            duration_seconds: 0.0,
        }
    }

    pub fn new(message: String, dialog_type: ToastNotificationType, duration_seconds: f32) -> Self {
        Self {
            message,
            dialog_type,
            display_until: Some(Instant::now() + Duration::from_secs_f32(duration_seconds)),
            duration_seconds,
        }
    }

    pub fn is_active(&self) -> bool {
        self.display_until
            .is_some_and(|until| Instant::now() < until)
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.is_active() {
            return;
        }

        egui::Area::new(egui::Id::new("toast_notification_area"))
            .interactable(false)
            .movable(false)
            .fixed_pos(ctx.input(|i| i.viewport_rect().right_top() + egui::vec2(0.0, 0.0)))
            .show(ctx, |ui| {
                let (text_color, bg_color) = match self.dialog_type {
                    ToastNotificationType::Info => (egui::Color32::WHITE, egui::Color32::BLUE),
                    ToastNotificationType::Success => {
                        (egui::Color32::WHITE, egui::Color32::DARK_GREEN)
                    }
                    ToastNotificationType::Warning => (egui::Color32::BLACK, egui::Color32::YELLOW),
                    ToastNotificationType::Error => (egui::Color32::WHITE, egui::Color32::RED),
                };

                egui::Frame::window(&ctx.global_style())
                    .fill(bg_color)
                    .stroke(egui::Stroke::new(1.0, text_color.gamma_multiply(0.5)))
                    .corner_radius(5.0)
                    .outer_margin(5.0)
                    .inner_margin(egui::Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width().min(400.0));
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(&self.message)
                                    .color(text_color)
                                    .strong(),
                            );
                        });
                    });
            });
    }
}
