use super::WaveformApp;
use crate::types::YRangeMode;
use eframe::egui;
use egui_plot::{
    Legend, Line, MarkerShape, Plot, PlotBounds, PlotPoint, PlotPoints, Points, Polygon, Text,
    VLine,
};
use std::time::Instant;

impl WaveformApp {
    const MARKER_LABELS_MAX_WIDTH_MS: f64 = 400.0;
    const MARKER_POINTS_MAX_WIDTH_MS: f64 = 4000.0;

    fn estimate_overview_bucket_width_ms(&self) -> f64 {
        self.selected_channels
            .iter()
            .filter_map(|name| {
                let raw_len = self.raw_data.get(name)?.len();
                let overview_len = self.overview_data.get(name)?.len();
                if raw_len == 0 || overview_len == 0 {
                    return None;
                }

                let bucket_count = if overview_len >= raw_len {
                    overview_len
                } else {
                    (overview_len / 2).max(1)
                };

                Some((raw_len as f64 * self.ms_per_point) / bucket_count as f64)
            })
            .reduce(f64::min)
            .unwrap_or(self.ms_per_point.max(0.1))
    }

    pub fn render_plots(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, max_ms: f64) {
        if !self.selected_channels.is_empty() {
            // 1. Overview Plot
            ui.vertical(|ui| {
                let overview_plot = Plot::new("overview_plot")
                    .height(40.0)
                    .show_axes([false, false])
                    .show_grid([false, false])
                    .allow_drag(false)
                    .allow_zoom(false)
                    .allow_scroll(false)
                    .allow_boxed_zoom(false);

                let is_dark = ctx.global_style().visuals.dark_mode;
                let bg_color = if is_dark {
                    egui::Color32::from_rgba_unmultiplied(20, 20, 20, 150)
                } else {
                    egui::Color32::from_rgba_unmultiplied(250, 250, 250, 120)
                };

                ui.scope(|ui| {
                    ui.style_mut().visuals.window_fill = bg_color;
                    ui.style_mut().visuals.window_corner_radius = 8.0.into();
                    overview_plot.show(ui, |plot_ui| {
                        for name in &self.channel_names {
                            if !self.selected_channels.contains(name) {
                                continue;
                            }
                            if let Some(pts) = self.overview_data.get(name) {
                                let color = self.get_channel_color(name);
                                plot_ui.line(
                                    Line::new(name, PlotPoints::from(pts.as_ref()))
                                        .color(color)
                                        .width(1.0),
                                );
                            }
                        }

                        let mut max_ov_val = self
                            .selected_channels
                            .iter()
                            .filter_map(|name| self.channel_peak_abs.get(name).copied())
                            .fold(0.0_f64, f64::max);
                        if max_ov_val == 0.0 {
                            max_ov_val = 1.0;
                        }
                        let view_y_range = max_ov_val * 1.2;
                        let view_y_min = -view_y_range;
                        let view_y_max = view_y_range;

                        let view_start = self.scroll_offset;
                        let view_end = self.scroll_offset + self.display_width_ms;
                        let rect_points = vec![
                            [view_start, view_y_min],
                            [view_end, view_y_min],
                            [view_end, view_y_max],
                            [view_start, view_y_max],
                        ];

                        plot_ui.polygon(
                            Polygon::new("viewport_rect", PlotPoints::new(rect_points))
                                .fill_color(egui::Color32::from_white_alpha(120))
                                .stroke(egui::Stroke::new(
                                    1.0,
                                    egui::Color32::from_black_alpha(120),
                                )),
                        );

                        if (plot_ui.response().hovered() || plot_ui.response().dragged())
                            && let Some(pointer) = plot_ui.pointer_coordinate()
                            && plot_ui.ctx().input(|i| i.pointer.primary_down())
                        {
                            let bucket_width = self.estimate_overview_bucket_width_ms();
                            let bucket_start =
                                (pointer.x / bucket_width).floor().max(0.0) * bucket_width;
                            let target_width = self.display_width_ms.max(bucket_width);
                            let new_offset = bucket_start + (bucket_width - target_width) * 0.5;
                            self.display_width_ms = target_width.min(max_ms.max(bucket_width));
                            let max_scroll = (max_ms - self.display_width_ms).max(0.0);
                            self.scroll_offset = new_offset.clamp(0.0, max_scroll);
                            self.should_set_plot_x_bounds = true;
                            self.selected_x_range_preset = None;
                        }

                        plot_ui.set_plot_bounds(PlotBounds::from_min_max(
                            [0.0, view_y_min],
                            [max_ms, view_y_max],
                        ));
                    });
                });
            });

            // 2. Main Plot
            let d_min = self.scroll_offset;
            let d_max = (self.scroll_offset + self.display_width_ms).min(max_ms);

            self.perf_stats.reset_frame_stats();
            self.x_min = d_min;
            self.x_max = d_max;
            self.cached_range = (d_min, d_max);
            let show_marker_points =
                self.show_markers && self.display_width_ms <= Self::MARKER_POINTS_MAX_WIDTH_MS;
            let show_marker_labels =
                show_marker_points && self.display_width_ms <= Self::MARKER_LABELS_MAX_WIDTH_MS;

            let start_downsample = Instant::now();
            let selected_vec: Vec<String> = self
                .channel_names
                .iter()
                .filter(|name| self.selected_channels.contains(*name))
                .cloned()
                .collect();
            let to_plot: Vec<(
                String,
                egui::Color32,
                std::sync::Arc<[egui_plot::PlotPoint]>,
            )> = selected_vec
                .into_iter()
                .filter_map(|n| {
                    let pts = self.get_displayed_points_for_channel(&n);
                    if pts.is_empty() {
                        return None;
                    }
                    let color = self.get_channel_color(&n);
                    Some((n, color, pts))
                })
                .collect();

            // Pre-calculate marker layouts
            struct PrecalcMarker {
                idx: usize,
                marker: crate::types::Marker,
                job: egui::text::LayoutJob,
                width: f32,
                color: egui::Color32,
            }
            let mut precalc_markers = Vec::new();

            if show_marker_labels {
                for (idx, marker) in self.markers.iter().enumerate() {
                    // Filter
                    if let Some(ch) = &marker.channel
                        && !self.selected_channels.contains(ch)
                    {
                        continue;
                    }
                    let m_color = egui::Color32::from_rgba_premultiplied(
                        marker.color[0],
                        marker.color[1],
                        marker.color[2],
                        marker.color[3],
                    );
                    // Bounds check using logic vars (approximate but sufficient for layout)
                    let is_off_left = marker.time < self.x_min;
                    let is_off_right = marker.time > self.x_max;
                    let prefix = if is_off_left {
                        "⬅ "
                    } else if is_off_right {
                        "➡ "
                    } else {
                        ""
                    };
                    let mut job = egui::text::LayoutJob::default();
                    let bg_color = m_color.gamma_multiply(0.5);
                    let icon = if prefix.is_empty() {
                        if marker.text.is_empty() {
                            " 📍 "
                        } else {
                            " 🏷 "
                        }
                    } else {
                        prefix
                    };
                    // Icon
                    job.append(
                        icon,
                        0.0,
                        egui::TextFormat {
                            font_id: egui::FontId::proportional(12.0),
                            color: egui::Color32::BLACK,
                            background: bg_color,
                            ..Default::default()
                        },
                    );
                    // Main Text (Custom Text + Value)
                    let text_part = if marker.text.is_empty() {
                        format!("{:.0} V", marker.value)
                    } else {
                        format!("{} ({:.0} V)", marker.text, marker.value)
                    };
                    job.append(
                        &text_part,
                        0.0,
                        egui::TextFormat {
                            font_id: egui::FontId::proportional(11.0),
                            color: egui::Color32::BLACK,
                            background: bg_color,
                            ..Default::default()
                        },
                    );
                    // Time
                    job.append(
                        &format!(" | {:.3} ms ", marker.time),
                        0.0,
                        egui::TextFormat {
                            font_id: egui::FontId::proportional(10.0),
                            color: egui::Color32::from_gray(40),
                            background: bg_color,
                            ..Default::default()
                        },
                    );
                    let galley = ui.painter().layout_job(job.clone());
                    let width = galley.size().x;
                    precalc_markers.push(PrecalcMarker {
                        idx,
                        marker: marker.clone(),
                        job,
                        width,
                        color: m_color,
                    });
                }
            }

            self.perf_stats.downsample_time_ms = start_downsample.elapsed().as_secs_f64() * 1000.0;

            let plot = Plot::new("waveform_plot")
                .allow_drag(true)
                .allow_zoom(true)
                .allow_boxed_zoom(true)
                .label_formatter(|n, v| format!("{}\n{:.2} ms\n{:.4}", n, v.x, v.y))
                .legend(Legend::default());

            let is_dark = ctx.global_style().visuals.dark_mode;
            let bg_color = if is_dark {
                egui::Color32::from_rgba_unmultiplied(20, 20, 20, 180)
            } else {
                egui::Color32::from_rgba_unmultiplied(245, 245, 245, 150)
            };

            let plot_res = ui
                .scope(|ui| {
                    ui.style_mut().visuals.window_fill = bg_color;
                    ui.style_mut().visuals.window_corner_radius = 8.0.into();
                    plot.show(ui, |p_ui| {
                        for (n, c, pts) in &to_plot {
                            p_ui.line(
                                Line::new(n.clone(), PlotPoints::from(pts.as_ref()))
                                    .color(*c)
                                    .width(2.0),
                            );
                        }
                        if self.show_cursors {
                            let val_a = self
                                .measurement_source
                                .as_ref()
                                .and_then(|src| {
                                    self.get_raw_value_at_time(src, self.cursor_a.unwrap_or(0.0))
                                })
                                .unwrap_or(0.0);
                            let val_b = self
                                .measurement_source
                                .as_ref()
                                .and_then(|src| {
                                    self.get_raw_value_at_time(src, self.cursor_b.unwrap_or(0.0))
                                })
                                .unwrap_or(0.0);

                            if let Some(pa) = self.cursor_a {
                                p_ui.vline(
                                    VLine::new("cur_a_l", pa)
                                        .color(egui::Color32::MAGENTA)
                                        .width(1.5),
                                );
                                p_ui.text(
                                    Text::new(
                                        "cur_a_t",
                                        PlotPoint::new(pa, val_a),
                                        egui::RichText::new(" A ")
                                            .color(egui::Color32::WHITE)
                                            .background_color(
                                                egui::Color32::MAGENTA.gamma_multiply(0.5),
                                            )
                                            .strong(),
                                    )
                                    .anchor(egui::Align2::CENTER_BOTTOM),
                                );
                            }
                            if let Some(pb) = self.cursor_b {
                                p_ui.vline(
                                    VLine::new("cur_b_l", pb)
                                        .color(egui::Color32::BLUE)
                                        .width(1.5),
                                );
                                p_ui.text(
                                    Text::new(
                                        "cur_b_t",
                                        PlotPoint::new(pb, val_b),
                                        egui::RichText::new(" B ")
                                            .color(egui::Color32::WHITE)
                                            .background_color(
                                                egui::Color32::BLUE.gamma_multiply(0.5),
                                            )
                                            .strong(),
                                    )
                                    .anchor(egui::Align2::CENTER_BOTTOM),
                                );
                            }
                        }

                        // --- Markers Rendering ---
                        if show_marker_points {
                            let bounds = p_ui.plot_bounds();
                            let x_min = bounds.min()[0];
                            let x_max = bounds.max()[0];
                            let y_min = bounds.min()[1];
                            let y_max = bounds.max()[1];

                            struct MarkerItem {
                                idx: usize,
                                width: f32,
                                screen_pos: egui::Pos2,
                                m_data: PrecalcMarker,
                                is_off_left: bool,
                            }
                            let mut on_screen_list = Vec::new();
                            let mut off_screen_list = Vec::new();
                            let input_state = p_ui.ctx().input(|i| i.clone());

                            for m in precalc_markers {
                                let is_off_left = m.marker.time < x_min;
                                let is_off_right = m.marker.time > x_max;

                                let draw_x = if is_off_left {
                                    x_min
                                } else if is_off_right {
                                    x_max
                                } else {
                                    m.marker.time
                                };
                                let draw_y = m.marker.value.clamp(y_min, y_max);
                                let screen_pos =
                                    p_ui.screen_from_plot(PlotPoint::new(draw_x, draw_y));

                                let item = MarkerItem {
                                    idx: m.idx,
                                    width: m.width,
                                    screen_pos,
                                    m_data: m,
                                    is_off_left,
                                };

                                if is_off_left || is_off_right {
                                    off_screen_list.push(item);
                                } else {
                                    on_screen_list.push(item);
                                }
                            }

                            for item in &on_screen_list {
                                p_ui.points(
                                    Points::new(
                                        "pt",
                                        vec![[item.m_data.marker.time, item.m_data.marker.value]],
                                    )
                                    .color(item.m_data.color)
                                    .radius(7.0)
                                    .shape(MarkerShape::Circle),
                                );
                            }

                            if show_marker_labels {
                                on_screen_list.sort_by(|a, b| {
                                    a.screen_pos
                                        .x
                                        .partial_cmp(&b.screen_pos.x)
                                        .unwrap_or(std::cmp::Ordering::Equal)
                                });
                                off_screen_list.sort_by(|a, b| {
                                    b.screen_pos
                                        .y
                                        .partial_cmp(&a.screen_pos.y)
                                        .unwrap_or(std::cmp::Ordering::Equal)
                                });

                                let mut placed_rects: Vec<egui::Rect> = Vec::new();
                                let label_height = 24.0;

                                for item in on_screen_list {
                                    let half_width = item.width / 2.0;
                                    let mut tier_idx = 0;
                                    let final_label_screen_pos;

                                    loop {
                                        let offset_y =
                                            50.0 + (tier_idx as f32) * (label_height + 4.0);
                                        let test_label_pos =
                                            item.screen_pos - egui::Vec2::new(0.0, offset_y);
                                        let rect = egui::Rect::from_min_max(
                                            test_label_pos
                                                - egui::Vec2::new(half_width + 4.0, label_height),
                                            test_label_pos + egui::Vec2::new(half_width + 4.0, 0.0),
                                        );

                                        if !placed_rects.iter().any(|r| r.intersects(rect))
                                            || tier_idx > 15
                                        {
                                            final_label_screen_pos = test_label_pos;
                                            placed_rects.push(rect);
                                            break;
                                        }
                                        tier_idx += 1;
                                    }

                                    let label_plot_pos =
                                        p_ui.plot_from_screen(final_label_screen_pos);
                                    p_ui.line(
                                        Line::new(
                                            "leader",
                                            PlotPoints::new(vec![
                                                [item.m_data.marker.time, item.m_data.marker.value],
                                                [label_plot_pos.x, label_plot_pos.y],
                                            ]),
                                        )
                                        .color(item.m_data.color)
                                        .style(egui_plot::LineStyle::Dashed { length: 5.0 })
                                        .width(1.5),
                                    );
                                    p_ui.text(
                                        Text::new(
                                            format!("mark{}", item.idx),
                                            label_plot_pos,
                                            item.m_data.job,
                                        )
                                        .anchor(egui::Align2::CENTER_BOTTOM),
                                    );

                                    let label_rect = egui::Rect::from_min_max(
                                        final_label_screen_pos
                                            - egui::Vec2::new(half_width + 4.0, label_height),
                                        final_label_screen_pos
                                            + egui::Vec2::new(half_width + 4.0, 0.0),
                                    );

                                    if let Some(ptr) = input_state.pointer.hover_pos()
                                        && label_rect.expand(4.0).contains(ptr)
                                    {
                                        if input_state
                                            .pointer
                                            .button_clicked(egui::PointerButton::Secondary)
                                            && input_state.modifiers.command
                                        {
                                            self.editing_marker_idx = Some(item.idx);
                                        } else if input_state
                                            .pointer
                                            .button_clicked(egui::PointerButton::Primary)
                                        {
                                            let width = self.ms_per_cycle * 4.0;
                                            let new_offset =
                                                item.m_data.marker.time - (width / 2.0);
                                            self.scroll_offset = new_offset;
                                            self.display_width_ms = width;
                                            self.should_set_plot_x_bounds = true;

                                            if let Some(ch) = &item.m_data.marker.channel {
                                                self.measurement_source = Some(ch.clone());
                                                self.selected_channels.insert(ch.clone());
                                            }

                                            let cur = p_ui.plot_bounds();
                                            let b = match self.y_range_mode {
                                                YRangeMode::Auto => PlotBounds::from_min_max(
                                                    [new_offset, cur.min()[1]],
                                                    [new_offset + width, cur.max()[1]],
                                                ),
                                                YRangeMode::Fixed(r) => PlotBounds::from_min_max(
                                                    [new_offset, -r],
                                                    [new_offset + width, r],
                                                ),
                                            };
                                            p_ui.set_plot_bounds(b);
                                        }
                                    }
                                }

                                for item in off_screen_list {
                                    let anchor = if item.is_off_left {
                                        egui::Align2::LEFT_BOTTOM
                                    } else {
                                        egui::Align2::RIGHT_BOTTOM
                                    };

                                    let mut nudge_y = 0.0;
                                    let final_label_screen_pos;
                                    let final_rect: egui::Rect;

                                    loop {
                                        let test_label_pos =
                                            item.screen_pos + egui::Vec2::new(0.0, nudge_y);

                                        let rect_min = if item.is_off_left {
                                            test_label_pos - egui::Vec2::new(0.0, label_height)
                                        } else {
                                            test_label_pos
                                                - egui::Vec2::new(item.width, label_height)
                                        };
                                        let rect = egui::Rect::from_min_size(
                                            rect_min,
                                            egui::Vec2::new(item.width + 4.0, label_height),
                                        );

                                        if !placed_rects.iter().any(|r| r.intersects(rect))
                                            || nudge_y.abs() > 400.0
                                        {
                                            final_label_screen_pos = test_label_pos;
                                            final_rect = rect;
                                            placed_rects.push(rect);
                                            break;
                                        }
                                        nudge_y -= label_height + 4.0;
                                    }

                                    let label_plot_pos =
                                        p_ui.plot_from_screen(final_label_screen_pos);
                                    p_ui.text(
                                        Text::new(
                                            format!("mark{}", item.idx),
                                            label_plot_pos,
                                            item.m_data.job,
                                        )
                                        .anchor(anchor),
                                    );

                                    if let Some(ptr) = input_state.pointer.hover_pos()
                                        && final_rect.expand(4.0).contains(ptr)
                                    {
                                        if input_state
                                            .pointer
                                            .button_clicked(egui::PointerButton::Secondary)
                                            && input_state.modifiers.command
                                        {
                                            self.editing_marker_idx = Some(item.idx);
                                        } else if input_state
                                            .pointer
                                            .button_clicked(egui::PointerButton::Primary)
                                        {
                                            let width = self.ms_per_cycle * 4.0;
                                            let new_offset =
                                                item.m_data.marker.time - (width / 2.0);
                                            self.scroll_offset = new_offset;
                                            self.display_width_ms = width;
                                            self.should_set_plot_x_bounds = true;

                                            if let Some(ch) = &item.m_data.marker.channel {
                                                self.measurement_source = Some(ch.clone());
                                                self.selected_channels.insert(ch.clone());
                                            }

                                            let cur = p_ui.plot_bounds();
                                            let b = match self.y_range_mode {
                                                YRangeMode::Auto => PlotBounds::from_min_max(
                                                    [new_offset, cur.min()[1]],
                                                    [new_offset + width, cur.max()[1]],
                                                ),
                                                YRangeMode::Fixed(r) => PlotBounds::from_min_max(
                                                    [new_offset, -r],
                                                    [new_offset + width, r],
                                                ),
                                            };
                                            p_ui.set_plot_bounds(b);
                                        }
                                    }
                                }
                            }
                        }

                        // --- Interaction Handling ---
                        if p_ui.response().hovered()
                            && let Some(pt) = p_ui.pointer_coordinate()
                        {
                            let input = p_ui.ctx().input(|i| i.clone());

                            // Ctrl + Click to Mark (Auto-detect logic)
                            if self.show_markers
                                && input.modifiers.command
                                && input.pointer.primary_clicked()
                            {
                                let mut best_match: Option<(String, f64, [u8; 4])> = None;
                                let mut min_dist = f32::MAX;

                                if let Some(pointer_screen) = input.pointer.hover_pos() {
                                    for ch_name in &self.selected_channels {
                                        if let Some(v) = self.get_raw_value_at_time(ch_name, pt.x) {
                                            let screen_pt =
                                                p_ui.screen_from_plot(PlotPoint::new(pt.x, v));
                                            let dist = screen_pt.distance(pointer_screen);
                                            if dist < min_dist && dist < 200.0 {
                                                min_dist = dist;
                                                let c = self.get_channel_color(ch_name).to_array();
                                                best_match = Some((ch_name.clone(), v, c));
                                            }
                                        }
                                    }
                                }

                                let (target_ch, val, m_color) = if let Some((name, v, c)) =
                                    best_match
                                {
                                    (Some(name), v, c)
                                } else if let Some(src) = &self.measurement_source {
                                    let v = self.get_raw_value_at_time(src, pt.x).unwrap_or(0.0);
                                    let c = self.get_channel_color(src).to_array();
                                    (Some(src.clone()), v, c)
                                } else {
                                    (None, 0.0, egui::Color32::ORANGE.to_array())
                                };

                                self.markers.push(crate::types::Marker {
                                    time: pt.x,
                                    value: val,
                                    text: String::new(),
                                    color: m_color,
                                    channel: target_ch,
                                });
                                self.editing_marker_idx = Some(self.markers.len() - 1);
                            }

                            // Shift + Click for Cursors
                            if self.show_cursors && input.modifiers.shift {
                                if input.pointer.primary_clicked() {
                                    self.cursor_a = Some(pt.x);
                                } else if input.pointer.secondary_clicked() {
                                    self.cursor_b = Some(pt.x);
                                }
                            }

                            // Alt + Right-click anywhere on plot opens FFT 分析 (pre-fill time range)
                            if input.modifiers.alt && input.pointer.secondary_clicked() {
                                self.show_fft_setup = true;
                                self.fft_selected_channels.clear();
                                if let (Some(a), Some(b)) = (self.cursor_a, self.cursor_b) {
                                    self.fft_start_ms = Some(a.min(b));
                                    self.fft_end_ms = Some(a.max(b));
                                } else {
                                    self.fft_start_ms = Some(self.scroll_offset);
                                    self.fft_end_ms =
                                        Some(self.scroll_offset + self.display_width_ms);
                                }
                            }
                        }

                        if self.should_set_plot_x_bounds {
                            let cur = p_ui.plot_bounds();
                            let s_min = self.scroll_offset;
                            let s_max = self.scroll_offset + self.display_width_ms;

                            let b = match self.y_range_mode {
                                YRangeMode::Auto => PlotBounds::from_min_max(
                                    [s_min, cur.min()[1]],
                                    [s_max, cur.max()[1]],
                                ),
                                YRangeMode::Fixed(r) => {
                                    PlotBounds::from_min_max([s_min, -r], [s_max, r])
                                }
                            };
                            p_ui.set_plot_bounds(b);
                        }
                    })
                })
                .inner;

            if self.should_set_plot_x_bounds {
                self.should_set_plot_x_bounds = false;
                ctx.request_repaint();
            } else {
                let b = plot_res.transform.bounds();
                if !self.should_set_plot_x_bounds
                    && ((b.min()[0] - self.scroll_offset).abs() > 0.01
                        || (b.width() - self.display_width_ms).abs() > 0.01)
                {
                    self.scroll_offset = b.min()[0];
                    self.display_width_ms = b.width();
                    self.x_min = b.min()[0];
                    self.x_max = b.max()[0];
                    self.invalidate_cache_if_needed(b.min()[0], b.max()[0]);
                    self.selected_x_range_preset = None;
                }
            }
        } else {
            ui.centered_and_justified(|ui| {
                ui.label("请加载文件并选择通道");
            });
        }
    }
}
