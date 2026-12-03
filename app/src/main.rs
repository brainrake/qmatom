//! qmatom — hydrogen atom orbital viewer.
//! One egui UI for desktop and the web, one GLSL raytracer for both.

mod charts;
mod gl;

use eframe::egui;
use egui::containers::{CentralPanel, Panel};
use gl::GlRenderer;
use qmatom_core::model::{
    Model, PhasorState, Sel, MODE_ANGLE, MODE_ROTATE_X, MODE_ROTATE_Y, MODE_ROTATE_Z,
    MODE_SLICE, SLICE_NONE, VIEW_COMPLEX, VIEW_NAMES,
};

fn rotate(rot: &mut [f64; 9], a1: f64, a2: f64) {
    let (r1c, r1s) = (a1.cos(), a1.sin());
    let (r2c, r2s) = (a2.cos(), a2.sin());
    let m2 = [
        r1c, -r1s * r2s, r2c * r1s, 0.0, r2c, r2s, -r1s, -r1c * r2s, r1c * r2c,
    ];
    let m1 = *rot;
    let mut r = [0.0f64; 9];
    for j in 0..3 {
        for i in 0..3 {
            let mut v = 0.0;
            for k in 0..3 {
                v += m1[k + j * 3] * m2[i + k * 3];
            }
            r[i + j * 3] = v;
        }
    }
    *rot = r;
}

struct Qmatom {
    model: Model,
    rot: [f64; 9],
    glr: Option<GlRenderer>,
    gl: Option<gl::Gl>,
    tex: Option<egui::TextureHandle>,
    open_view: bool,
    open_slice: bool,
    open_mouse: bool,
    open_samples: bool,
    open_n: bool,
    open_l: bool,
    open_m: bool,
    now_ms: f64,
}

impl Qmatom {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let gl = cc.gl.clone();
        let glr = gl.as_ref().and_then(|g| GlRenderer::new(g.as_ref()));
        if glr.is_none() {
            log::warn!("no glow context; the view will stay black");
        }
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        cc.egui_ctx.options_mut(|o| o.theme_preference = egui::ThemePreference::Dark);
        cc.egui_ctx.style_mut_of(egui::Theme::Dark, |st| {
            st.spacing.item_spacing = egui::vec2(6.0, 5.0);
            st.spacing.button_padding = egui::vec2(6.0, 3.0);
        });
        let mut model = Model::new();
        model.orbital_changed();
        let mut rot = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        rotate(&mut rot, 0.0, -std::f64::consts::FRAC_PI_2);
        Self { model, rot, glr, gl, tex: None, open_view: false, open_slice: false, open_mouse: false, open_samples: false, open_n: false, open_l: false, open_m: false, now_ms: 0.0 }
    }

    /// Plain-widget dropdown: a button plus a list rendered below it.
    /// (egui popup menus swallow pointer clicks in this build.)
    fn dropdown_button(ui: &mut egui::Ui, width: f32, text: &str, open: &mut bool) {
        let btn = egui::Button::new(
            egui::RichText::new(format!("{text}  ▾")).size(12.0),
        )
        .min_size(egui::vec2(width, 20.0));
        if ui.add(btn).clicked() {
            *open = !*open;
        }
    }

    fn dropdown_list(
        ui: &mut egui::Ui,
        width: f32,
        labels: &[String],
        selected_idx: usize,
    ) -> Option<usize> {
        let mut picked = None;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                for (i, label) in labels.iter().enumerate() {
                    if ui
                        .add_sized(
                            [width, 18.0],
                            egui::Button::new(label).selected(i == selected_idx),
                        )
                        .clicked()
                    {
                        picked = Some(i);
                        break;
                    }
                }
            });
        });
        picked
    }

    fn section_header(ui: &mut egui::Ui, text: &str) {
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(text.to_uppercase())
                .size(10.0)
                .color(egui::Color32::from_gray(120)),
        );
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.label(egui::RichText::new("qmatom").size(16.0).strong());
        ui.label(
            egui::RichText::new("hydrogen orbital viewer")
                .size(10.0)
                .color(egui::Color32::from_gray(110)),
        );

        Self::section_header(ui, "Orbital");
        let view_labels: Vec<String> = VIEW_NAMES.iter().map(|n| n.to_string()).collect();
        Self::dropdown_button(ui, ui.available_width() - 8.0, VIEW_NAMES[self.model.view_index], &mut self.open_view);
        if self.open_view {
            if let Some(i) = Self::dropdown_list(ui, ui.available_width() - 8.0, &view_labels, self.model.view_index) {
                self.model.view_index = i;
                self.open_view = false;
                self.model.rebuild_phasors();
                self.model.selected_state = None;
                if self.model.view_index <= VIEW_COMPLEX {
                    self.model.mouse_mode = MODE_ANGLE;
                    if self.model.view_index == VIEW_COMPLEX {
                        self.model.m_choice = -self.model.l_choice;
                    }
                    self.model.orbital_changed();
                }
            }
        }
        if self.model.view_index <= VIEW_COMPLEX {
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.label("n");
                Self::dropdown_button(ui, 60.0, &self.model.n_choice.to_string(), &mut self.open_n);
            });
            if self.open_n {
                let nv: Vec<String> = (1..=16i32).map(|v| v.to_string()).collect();
                if let Some(i) = Self::dropdown_list(ui, 60.0, &nv, (self.model.n_choice - 1) as usize) {
                    self.model.n_choice = i as i32 + 1;
                    self.open_n = false;
                    changed = true;
                }
            }
            ui.horizontal(|ui| {
                ui.label("l");
                Self::dropdown_button(ui, 60.0, &self.model.l_choice.to_string(), &mut self.open_l);
            });
            if self.open_l {
                let lv: Vec<String> = (0..self.model.n_choice).map(|v| v.to_string()).collect();
                if let Some(i) = Self::dropdown_list(ui, 60.0, &lv, self.model.l_choice as usize) {
                    self.model.l_choice = i as i32;
                    self.open_l = false;
                    changed = true;
                }
            }
            ui.horizontal(|ui| {
                ui.label("m");
                Self::dropdown_button(ui, 60.0, &self.model.m_choice.to_string(), &mut self.open_m);
            });
            if self.open_m {
                let (lo, hi) = if self.model.view_index == VIEW_COMPLEX {
                    (-self.model.l_choice, self.model.l_choice)
                } else {
                    (0, 2 * self.model.l_choice)
                };
                let mv: Vec<String> = (lo..=hi).map(|v| v.to_string()).collect();
                if let Some(i) = Self::dropdown_list(ui, 60.0, &mv, (self.model.m_choice - lo) as usize) {
                    self.model.m_choice = i as i32 + lo;
                    self.open_m = false;
                    changed = true;
                }
            }
            if changed {
                self.model.orbital_changed();
                self.model.rebuild_phasors();
            }
        }

        Self::section_header(ui, "View");
        ui.horizontal(|ui| {
            Self::dropdown_button(ui, 112.0, ["No Slicing", "X Slice", "Y Slice", "Z Slice"][self.model.slice_sel], &mut self.open_slice);
            if self.model.view_index > VIEW_COMPLEX {
                Self::dropdown_button(ui, 112.0, ["View", "Rotate X", "Rotate Y", "Rotate Z", "Slice"][self.model.mouse_mode.min(4)], &mut self.open_mouse);
            }
        });
        if self.open_slice {
            let labels: Vec<String> = ["No Slicing", "X Slice", "Y Slice", "Z Slice"].iter().map(|n| n.to_string()).collect();
            if let Some(i) = Self::dropdown_list(ui, 112.0, &labels, self.model.slice_sel) {
                self.model.slice_sel = i;
                self.open_slice = false;
                if i != SLICE_NONE {
                    self.model.mouse_mode = MODE_SLICE;
                }
            }
        }
        if self.open_mouse {
            let labels: Vec<String> = ["View", "Rotate X", "Rotate Y", "Rotate Z", "Slice"].iter().map(|n| n.to_string()).collect();
            if let Some(i) = Self::dropdown_list(ui, 112.0, &labels, self.model.mouse_mode.min(4)) {
                self.model.mouse_mode = i;
                self.open_mouse = false;
            }
        }
        let samples = [9usize, 15, 25, 35, 45, 55];
        Self::dropdown_button(ui, ui.available_width() - 8.0, &format!("Samples = {}", self.model.samples), &mut self.open_samples);
        if self.open_samples {
            let labels: Vec<String> = samples.iter().map(|s| format!("Samples = {s}")).collect();
            if let Some(i) = Self::dropdown_list(ui, ui.available_width() - 8.0, &labels, samples.iter().position(|&s| s == self.model.samples).unwrap_or(1)) {
                self.model.samples = samples[i];
                self.open_samples = false;
            }
        }

        Self::section_header(ui, "Display");
        ui.columns(2, |cols| {
            cols[0].checkbox(&mut self.model.color, "Phase color");
            cols[1].checkbox(&mut self.model.stopped, "Stopped");
        });
        ui.columns(2, |cols| {
            cols[0].checkbox(&mut self.model.cubic, "Cubic f");
            cols[1].checkbox(&mut self.model.axes_view, "Axes");
        });
        ui.columns(2, |cols| {
            cols[0].checkbox(&mut self.model.dimensions, "Dimensions");
            cols[1].checkbox(&mut self.model.auto_zoom, "Auto scale");
        });
        ui.columns(2, |cols| {
            cols[0].checkbox(&mut self.model.animated_zoom, "Anim. scale");
            cols[1].checkbox(&mut self.model.always_norm, "Always norm.");
        });

        Self::section_header(ui, "Charts");
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.model.show_energy, "Energy");
            ui.checkbox(&mut self.model.show_l, "L");
            ui.checkbox(&mut self.model.show_l2, "L²");
            ui.checkbox(&mut self.model.show_radial, "Radial");
        });

        Self::section_header(ui, "Render");
        ui.spacing_mut().slider_width = (ui.available_width() - 96.0).max(80.0);
        egui::Grid::new("render_settings")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Speed");
                ui.add(egui::Slider::new(&mut self.model.speed, 1.0..=180.0).show_value(false));
                ui.end_row();

                ui.label("Brightness");
                let mut bar = self.model.brightness_bar;
                if ui
                    .add(egui::Slider::new(&mut bar, 1..=4000).show_value(false))
                    .changed()
                    && self.model.best_brightness != 0.0
                {
                    self.model.user_bright_mult =
                        (bar as f64 / 100.0).exp() / self.model.best_brightness;
                }
                ui.end_row();

                ui.label("Resolution");
                if ui
                    .add(egui::Slider::new(&mut self.model.resolution, 20..=600).show_value(false))
                    .changed()
                {
                    self.model.resolution &= !1;
                }
                ui.end_row();

                ui.label("Scale");
                let mut scale = self.model.scale_bar;
                if ui
                    .add(egui::Slider::new(&mut scale, 5..=1620).show_value(false))
                    .changed()
                {
                    self.model.scale_bar = scale;
                    self.model.manual_scale = true;
                }
                ui.end_row();
            });

        Self::section_header(ui, "Actions");
        ui.horizontal(|ui| {
            if ui.button("Clear").clicked() {
                self.model.do_clear();
                self.model.selected_state = None;
                self.model.rebuild_phasors();
            }
            if ui.button("Normalize").clicked() {
                self.model.normalize();
            }
            if ui.button("Maximize").clicked() {
                self.model.maximize();
            }
        });
        if self.model.view_index > VIEW_COMPLEX {
            Self::section_header(ui, "States");
            self.phasors(ui);
        }
        ui.add_space(8.0);
    }

    fn view(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let (rect, response) = ui.allocate_exact_size(avail, egui::Sense::drag());
        self.model.last_view_w = rect.width() as f64;
        self.model.last_view_h = rect.height() as f64;
        // paint the raytraced frame into the rect
        if let (Some(glr), Some(gl)) = (self.glr.as_mut(), self.gl.as_ref()) {
            let gh = (self.model.resolution.max(2) & !1) as i32;
            let aspect = if rect.height() > 1.0 {
                (rect.width() / rect.height()).clamp(0.1, 10.0)
            } else {
                1.0
            };
            let gw = ((gh as f32 * aspect).round() as i32).clamp(4, 2048);
            let pixels = glr.render(gl, &self.model, &self.rot, gw, gh);
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [gw as usize, gh as usize],
                pixels,
            );
            match self.tex.as_mut() {
                Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                None => {
                    self.tex = Some(ui.ctx().load_texture(
                        "orbital",
                        image,
                        egui::TextureOptions::LINEAR,
                    ))
                }
            }
        }
        if let Some(tex) = self.tex.as_ref() {
            ui.painter().image(
                tex.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        // drag handling
        if response.dragged() {
            let d = ui.ctx().input(|i| i.pointer.delta());
            match self.model.mouse_mode {
                MODE_ANGLE => rotate(
                    &mut self.rot,
                    (d.x as f64 / 40.0).clamp(-1.5, 1.5),
                    -(d.y as f64 / 40.0).clamp(-1.5, 1.5),
                ),
                MODE_ROTATE_X => {
                    self.model.rotate_pattern_xy((d.x + d.y) as f64 / 40.0, true)
                }
                MODE_ROTATE_Y => {
                    self.model.rotate_pattern_xy((d.x + d.y) as f64 / 40.0, false)
                }
                MODE_ROTATE_Z => self.model.rotate_pattern_z((d.x + d.y) as f64 / 40.0),
                MODE_SLICE => {
                    if let Some(pos) = ui.ctx().input(|i| i.pointer.latest_pos()) {
                        self.move_slice(pos, rect);
                    }
                }
                _ => {}
            }
        }
        // status line
        ui.painter().text(
            rect.right_bottom() + egui::vec2(-8.0, -6.0),
            egui::Align2::RIGHT_BOTTOM,
            format!(
                "n={} l={} m={}   scale={}  bright={}",
                self.model.n_choice, self.model.l_choice, self.model.m_choice,
                self.model.scale_bar, self.model.brightness_bar
            ),
            egui::FontId::monospace(10.0),
            egui::Color32::from_gray(120),
        );
    }

    fn move_slice(&mut self, pos: egui::Pos2, rect: egui::Rect) {
        let (x, y) = (
            (pos.x - rect.left()) as f64,
            (pos.y - rect.top()) as f64,
        );
        let (vw, vh) = (rect.width() as f64, rect.height() as f64);
        let zoom = if self.model.slice_sel != SLICE_NONE { gl::ZOOM_SLICED } else { gl::ZOOM };
        let mut scalex = vw * zoom / 2.0;
        let mut scaley = vh * zoom / 2.0;
        let aratio = vw / vh;
        if aratio < 1.0 {
            scaley *= aratio;
        } else {
            scalex /= aratio;
        }
        let vx0 = (x - vw / 2.0) / scalex;
        let vy0 = -(y - vh / 2.0) / scaley;
        let rot = self.rot;
        let (mx, my, mz) = (
            gl::VIEW_DIST * rot[2],
            gl::VIEW_DIST * rot[5],
            gl::VIEW_DIST * rot[8],
        );
        let (mvx, mvy, mvz) = (
            vx0 * rot[0] + vy0 * rot[1] - rot[2],
            vx0 * rot[3] + vy0 * rot[4] - rot[5],
            vx0 * rot[6] + vy0 * rot[7] - rot[8],
        );
        let axis = self.model.slice_sel.saturating_sub(1);
        let mut n = [0.0f64; 3];
        n[axis] = 1.0;
        let mut pp = [0.0f64; 3];
        pp[axis] = self.model.slice_val;
        let t = ((pp[0] - mx) * n[0] + (pp[1] - my) * n[1] + (pp[2] - mz) * n[2])
            / (n[0] * mvx + n[1] * mvy + n[2] * mvz);
        self.model.slice_val = (mx + mvx * t).clamp(-0.99, 0.99);
    }

    fn phasors(&mut self, ui: &mut egui::Ui) {
        if self.model.phasors.is_empty() {
            ui.label("no states");
            return;
        }
        // group by the row the model laid them out on (n / Lz / Lx / ...)
        let mut order: Vec<usize> = (0..self.model.phasors.len()).collect();
        order.sort_by(|&a, &b| {
            let (pa, pb) = (&self.model.phasors[a], &self.model.phasors[b]);
            pa.y.partial_cmp(&pb.y).unwrap().then(pa.x.partial_cmp(&pb.x).unwrap())
        });
        let mut clicked = None;
        let mut current_y = f64::NAN;
        let mut idx = 0;
        while idx < order.len() {
            let row_y = self.model.phasors[order[idx]].y;
            if (row_y - current_y).abs() > 1.0 {
                current_y = row_y;
                let label = self
                    .model
                    .phasor_rows
                    .iter()
                    .find(|(y, _)| (y - row_y).abs() < 1.0)
                    .map(|(_, l)| l.clone());
                if let Some(text) = label {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(text)
                            .size(10.0)
                            .color(egui::Color32::from_gray(120)),
                    );
                }
            }
            ui.horizontal_wrapped(|ui| {
                while idx < order.len() && (self.model.phasors[order[idx]].y - row_y).abs() < 1.0 {
                    let i = order[idx];
                    idx += 1;
                    let p = self.model.phasors[i].clone();
                    let (re, im, mag) = match p.state {
                        PhasorState::Basis(b) => {
                            let st = &self.model.states[b];
                            (st.re, st.im, st.mag())
                        }
                        PhasorState::Derived { basis, idx } => {
                            let d = &self.model.bases[basis].alt_states[idx];
                            (d.re, d.im, d.mag())
                        }
                    };
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(18.0, 18.0),
                        egui::Sense::click(),
                    );
                    let painter = ui.painter();
                    let c = rect.center();
                    let r = 8.0;
                    painter.circle_stroke(
                        c,
                        r,
                        egui::Stroke::new(
                            1.0,
                            egui::Color32::from_gray(90),
                        ),
                    );
                    painter.line_segment(
                        [egui::pos2(c.x - r, c.y), egui::pos2(c.x + r, c.y)],
                        egui::Stroke::new(0.5, egui::Color32::from_gray(45)),
                    );
                    painter.line_segment(
                        [egui::pos2(c.x, c.y - r), egui::pos2(c.x, c.y + r)],
                        egui::Stroke::new(0.5, egui::Color32::from_gray(45)),
                    );
                    let len = (mag.max(0.0) as f32).min(1.0) * (r - 1.0);
                    let scale = if mag > 1e-9 {
                        len / mag as f32
                    } else {
                        0.0
                    };
                    let tip = egui::pos2(
                        c.x + re as f32 * scale,
                        c.y - im as f32 * scale,
                    );
                    let col = if self.model.selected_phasor == Some(i) {
                        egui::Color32::YELLOW
                    } else {
                        egui::Color32::WHITE
                    };
                    painter.line_segment([c, tip], egui::Stroke::new(1.2, col));
                    painter.circle_filled(tip, 1.2, col);
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                }
            });
        }
        if let Some(i) = clicked {
            self.model.selected_phasor = Some(i);
            self.model.selected_state = Some(match self.model.phasors[i].state {
                PhasorState::Basis(idx) => Sel::Basis(idx),
                PhasorState::Derived { basis, idx } => Sel::Derived { basis, idx },
            });
            self.model.edit_mag_click();
        }
    }
}

impl eframe::App for Qmatom {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time) * 1000.0;
        let dt = if self.now_ms == 0.0 { 16.0 } else { now - self.now_ms };
        self.now_ms = now;
        self.model.update(now);
        if !self.model.stopped {
            ctx.request_repaint();
        }
        let _ = dt;

        Panel::left("controls")
            .resizable(true)
            .min_size(240.0)
            .max_size(340.0)
            .default_size(266.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.sidebar(ui));
            });
        if self.model.show_energy || self.model.show_l || self.model.show_l2 || self.model.show_radial {
            Panel::bottom("charts")
                .exact_size(88.0)
                .show(ui, |ui| {
                    let which = [
                        self.model.show_energy,
                        self.model.show_l,
                        self.model.show_l2,
                        self.model.show_radial,
                    ];
                    let n = which.iter().filter(|b| **b).count().max(1) as f32;
                    let rect = ui.available_rect_before_wrap();
                    let w = rect.width() / n;
                    let painter = ui.painter().clone();
                    let mut x = rect.left();
                    let r = |x: f32| {
                        egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(w, rect.height()))
                    };
                    let label = |rect: egui::Rect, text: &str| {
                        painter.text(
                            rect.left_top() + egui::vec2(5.0, 8.0),
                            egui::Align2::LEFT_TOP,
                            text,
                            egui::FontId::monospace(10.0),
                            egui::Color32::from_gray(130),
                        );
                    };
                    if self.model.show_energy {
                        let rect = r(x);
                        charts::energy(&painter, rect, &self.model);
                        label(rect, "ENERGY  E / RYDBERG");
                        x += w;
                    }
                    if self.model.show_l {
                        let rect = r(x);
                        charts::ldist(&painter, rect, &self.model, false);
                        label(rect, "ANGULAR MOMENTUM L");
                        x += w;
                    }
                    if self.model.show_l2 {
                        let rect = r(x);
                        charts::ldist(&painter, rect, &self.model, true);
                        label(rect, "L²  BY  m²");
                        x += w;
                    }
                    if self.model.show_radial {
                        let rect = r(x);
                        charts::radial(&painter, rect, &self.model);
                        label(rect, "RADIAL  |R|² r²");
                    }
                });
        }
        CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
            .show(ui, |ui| self.view(ui));
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
        env_logger::init();
        let options = eframe::NativeOptions {
            renderer: eframe::Renderer::Glow,
            viewport: egui::ViewportBuilder::default().with_inner_size([1120.0, 760.0]),
            ..Default::default()
        };
        eframe::run_native(
            "qmatom",
            options,
            Box::new(|cc| Ok(Box::new(Qmatom::new(cc)))),
        )
    .expect("failed to start qmatom");
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub async fn start() -> Result<(), wasm_bindgen::JsValue> {
    console_error_panic_hook::set_once();
    let document = web_sys::window().unwrap().document().unwrap();
    let canvas = document
        .get_element_by_id("qmatom_canvas")
        .ok_or("missing #qmatom_canvas")?
        .dyn_into::<web_sys::HtmlCanvasElement>()?;
    let options = eframe::WebOptions::default();
    eframe::WebRunner::new()
        .start(canvas, options, Box::new(|cc| Ok(Box::new(Qmatom::new(cc)))))
        .await
}
