//! qmatom native — gpui port of Paul Falstad's Hydrogen Atom Orbital Viewer.

mod gl_render;
mod render;

use gpui::prelude::*;
use gpui::*;
use image::Frame;
use qmatom_core::model::{
    Model, PhasorState, Sel, MODE_ANGLE, MODE_ROTATE_X, MODE_ROTATE_Y, MODE_ROTATE_Z,
    MODE_SLICE, SLICE_NONE, VIEW_COMPLEX, VIEW_NAMES,
};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

const SIDEBAR: f32 = 264.0;

fn rotate_into(rot: &mut [f64; 9], a1: f64, a2: f64) {
    let (r1c, r1s) = (a1.cos(), a1.sin());
    let (r2c, r2s) = (a2.cos(), a2.sin());
    let m2 = [
        r1c,
        -r1s * r2s,
        r2c * r1s,
        0.0,
        r2c,
        r2s,
        -r1s,
        -r1c * r2s,
        r1c * r2c,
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

fn m_bounds(view: usize, l: i32) -> (i32, i32) {
    if view <= VIEW_COMPLEX {
        if l == 0 {
            (0, 0)
        } else {
            (0, l * 2)
        }
    } else {
        (-l, l)
    }
}

struct Qmatom {
    model: Model,
    gl: Option<gl_render::GlRenderer>,
    rot: [f64; 9],
    image: Option<Arc<RenderImage>>,
    last_x_rot: f64,
    last_y_rot: f64,
    pressed: bool,
    mouse: Point<Pixels>,
    view_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    now_ms: f64,
    fps_frames: u32,
    fps_t: f64,
    fps: i32,
    started: Instant,
}

impl Qmatom {
    fn new() -> Self {
        let mut model = Model::new();
        model.orbital_changed();
        let mut rot = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        rotate_into(&mut rot, 0.0, -std::f64::consts::FRAC_PI_2);
        let gl = gl_render::GlRenderer::new();
        if gl.is_none() {
            log::warn!("EGL/GLES unavailable; falling back to the CPU raytracer");
        }
        Self {
            model,
            gl,
            rot,
            image: None,
            last_x_rot: 0.0,
            last_y_rot: 0.0,
            pressed: false,
            mouse: point(px(0.0), px(0.0)),
            view_bounds: Rc::new(Cell::new(None)),
            now_ms: 0.0,
            fps_frames: 0,
            fps_t: 0.0,
            fps: 0,
            started: Instant::now(),
        }
    }

    fn step_inertia(&mut self, dt: f64) {
        if !self.pressed && (self.last_x_rot != 0.0 || self.last_y_rot != 0.0) {
            let ts = dt / 20.0;
            rotate_into(&mut self.rot, self.last_x_rot * ts, self.last_y_rot * ts);
        }
    }

    fn drag(&mut self, pos: Point<Pixels>) {
        let (dx, dy) = (
            f64::from(pos.x - self.mouse.x),
            f64::from(pos.y - self.mouse.y),
        );
        self.mouse = pos;
        match self.model.mouse_mode {
            MODE_ANGLE => {
                self.last_x_rot = (dx / 40.0).clamp(-1.5, 1.5);
                self.last_y_rot = (dy / 40.0).clamp(-1.5, 1.5) * -1.0;
                rotate_into(&mut self.rot, self.last_x_rot, self.last_y_rot);
            }
            MODE_ROTATE_X => self.model.rotate_pattern_xy((dx + dy) / 40.0, true),
            MODE_ROTATE_Y => self.model.rotate_pattern_xy((dx + dy) / 40.0, false),
            MODE_ROTATE_Z => self.model.rotate_pattern_z((dx + dy) / 40.0),
            MODE_SLICE => self.move_slice(pos),
            _ => {}
        }
    }

    fn move_slice(&mut self, pos: Point<Pixels>) {
        let Some(b) = self.view_bounds.get() else { return };
        let (x, y) = (
            f64::from(pos.x - b.origin.x),
            f64::from(pos.y - b.origin.y),
        );
        let (vw, vh) = (f64::from(b.size.width), f64::from(b.size.height));
        let zoom = if self.model.slice_sel != SLICE_NONE {
            render::ZOOM_SLICED
        } else {
            render::ZOOM
        };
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
        let mx = render::VIEW_DIST * rot[2];
        let my = render::VIEW_DIST * rot[5];
        let mz = render::VIEW_DIST * rot[8];
        let mvx = vx0 * rot[0] + vy0 * rot[1] - rot[2];
        let mvy = vx0 * rot[3] + vy0 * rot[4] - rot[5];
        let mvz = vx0 * rot[6] + vy0 * rot[7] - rot[8];
        let axis = self.model.slice_sel.saturating_sub(1);
        let mut n = [0.0f64; 3];
        n[axis] = 1.0;
        let mut pp = [0.0f64; 3];
        pp[axis] = self.model.slice_val;
        let t = ((pp[0] - mx) * n[0] + (pp[1] - my) * n[1] + (pp[2] - mz) * n[2])
            / (n[0] * mvx + n[1] * mvy + n[2] * mvz);
        self.model.slice_val = (mx + mvx * t).clamp(-0.99, 0.99);
    }
}

// ---------- small UI helpers ----------
fn group(title: &'static str, children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .px(px(10.0))
        .py(px(8.0))
        .border_b_1()
        .border_color(rgb(0x1c1c22))
        .child(
            div()
                .text_size(px(10.0))
                .text_color(rgb(0x5a5a66))
                .child(title.to_uppercase()),
        )
        .children(children)
        .into_any()
}

fn row(label: &'static str, value: String, on_minus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static, on_plus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(div().w(px(72.0)).text_color(rgb(0x8aa39a)).child(label))
        .child(
            div()
                .id(SharedString::from(format!("{label}-minus")))
                .px(px(6.0))
                .py(px(1.0))
                .rounded(px(3.0))
                .bg(rgb(0x16161c))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x22222c)))
                .child("−")
                .on_click(on_minus),
        )
        .child(
            div()
                .min_w(px(48.0))
                .text_center()
                .text_color(rgb(0xd6d6dc))
                .child(value),
        )
        .child(
            div()
                .id(SharedString::from(format!("{label}-plus")))
                .px(px(6.0))
                .py(px(1.0))
                .rounded(px(3.0))
                .bg(rgb(0x16161c))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x22222c)))
                .child("+")
                .on_click(on_plus),
        )
        .into_any()
}

fn toggle(label: &'static str, on: bool, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> AnyElement {
    div()
        .id(SharedString::from(format!("toggle-{label}")))
        .flex()
        .items_center()
        .gap(px(6.0))
        .cursor_pointer()
        .child(div().w(px(12.0)).child(if on { "✓" } else { " " }))
        .child(
            div()
                .text_color(if on { rgb(0xa8d8a8) } else { rgb(0x74747e) })
                .child(label),
        )
        .on_click(handler)
        .into_any()
}

impl Render for Qmatom {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = self.started.elapsed().as_secs_f64() * 1000.0;
        let dt = if self.now_ms == 0.0 { 16.0 } else { now - self.now_ms };
        self.now_ms = now;
        self.model.update(now);
        self.step_inertia(dt);
        if !self.model.stopped {
            window.request_animation_frame();
        }

        self.fps_frames += 1;
        if now - self.fps_t > 1000.0 {
            self.fps = (self.fps_frames as f64 * 1000.0 / (now - self.fps_t)) as i32;
            self.fps_frames = 0;
            self.fps_t = now;
        }

        let grid = (self.model.resolution.max(2) & !1) as usize;
        let pixels = match self.gl.as_mut() {
            Some(g) => g.render(&self.model, &self.rot, grid as i32, grid as i32),
            None => render::render_cpu(&self.model, &self.rot, grid, grid),
        };
        let buf = image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(
            grid as u32,
            grid as u32,
            pixels,
        )
        .unwrap();
        let image = Arc::new(RenderImage::new([Frame::new(buf)]));
        self.image = Some(image.clone());

        // ---------- sidebar ----------
        let view = self.model.view_index;
        let single = view <= VIEW_COMPLEX;
        let mut groups: Vec<AnyElement> = Vec::new();

        // Orbital
        let mut orbital: Vec<AnyElement> = Vec::new();
        orbital.push(
            div()
                .id("cycle-view")
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(3.0))
                .bg(rgb(0x16161c))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x22222c)))
                .child(VIEW_NAMES[view])
                .on_click(cx.listener(|this, _e: &ClickEvent, _, cx| {
                    let v = (this.model.view_index + 1) % VIEW_NAMES.len();
                    this.model.view_index = v;
                    this.model.rebuild_phasors();
                    this.model.selected_state = None;
                    if v <= VIEW_COMPLEX {
                        this.model.mouse_mode = MODE_ANGLE;
                        this.model.orbital_changed();
                    }
                    cx.notify();
                }))
                .into_any(),
        );
        if single {
            let n = self.model.n_choice;
            orbital.push(row(
                "n",
                n.to_string(),
                cx.listener(|this, _e, _, cx| {
                    this.model.n_choice = (this.model.n_choice - 1).max(1);
                    if this.model.l_choice >= this.model.n_choice {
                        this.model.l_choice = this.model.n_choice - 1;
                    }
                    this.model.orbital_changed();
                    cx.notify();
                }),
                cx.listener(|this, _e, _, cx| {
                    this.model.n_choice = (this.model.n_choice + 1).min(16);
                    this.model.orbital_changed();
                    cx.notify();
                }),
            ));
            orbital.push(row(
                "l",
                self.model.l_choice.to_string(),
                cx.listener(|this, _e, _, cx| {
                    this.model.l_choice = (this.model.l_choice - 1).max(0);
                    this.model.m_choice = 0;
                    this.model.orbital_changed();
                    cx.notify();
                }),
                cx.listener(|this, _e, _, cx| {
                    this.model.l_choice = (this.model.l_choice + 1).min(this.model.n_choice - 1);
                    this.model.m_choice = 0;
                    this.model.orbital_changed();
                    cx.notify();
                }),
            ));
            orbital.push(row(
                "m",
                self.model.m_choice.to_string(),
                cx.listener(|this, _e, _, cx| {
                    let (lo, _hi) = m_bounds(this.model.view_index, this.model.l_choice);
                    this.model.m_choice = (this.model.m_choice - 1).max(lo);
                    this.model.orbital_changed();
                    cx.notify();
                }),
                cx.listener(|this, _e, _, cx| {
                    let (_lo, hi) = m_bounds(this.model.view_index, this.model.l_choice);
                    this.model.m_choice = (this.model.m_choice + 1).min(hi);
                    this.model.orbital_changed();
                    cx.notify();
                }),
            ));
        }
        groups.push(group("Orbital", orbital));

        // View
        let mut vg: Vec<AnyElement> = Vec::new();
        vg.push(row(
            "slice",
            ["off", "x", "y", "z"][self.model.slice_sel].to_string(),
            cx.listener(|this, _e, _, cx| {
                this.model.slice_sel = (this.model.slice_sel + 3) % 4;
                if this.model.slice_sel != SLICE_NONE {
                    this.model.mouse_mode = MODE_SLICE;
                }
                cx.notify();
            }),
            cx.listener(|this, _e, _, cx| {
                this.model.slice_sel = (this.model.slice_sel + 1) % 4;
                if this.model.slice_sel != SLICE_NONE {
                    this.model.mouse_mode = MODE_SLICE;
                }
                cx.notify();
            }),
        ));
        if !single {
            vg.push(row(
                "mouse",
                ["view", "rot x", "rot y", "rot z", "slice"][self.model.mouse_mode.min(4)]
                    .to_string(),
                cx.listener(|this, _e, _, cx| {
                    this.model.mouse_mode = (this.model.mouse_mode + 4) % 5;
                    cx.notify();
                }),
                cx.listener(|this, _e, _, cx| {
                    this.model.mouse_mode = (this.model.mouse_mode + 1) % 5;
                    cx.notify();
                }),
            ));
        }
        vg.push(row(
            "samples",
            self.model.samples.to_string(),
            cx.listener(|this, _e, _, cx| {
                let i = [9usize, 15, 25, 35, 45, 55]
                    .iter()
                    .position(|s| *s == this.model.samples)
                    .unwrap_or(1);
                this.model.samples = [9usize, 15, 25, 35, 45, 55][i.saturating_sub(1)];
                cx.notify();
            }),
            cx.listener(|this, _e, _, cx| {
                let i = [9usize, 15, 25, 35, 45, 55]
                    .iter()
                    .position(|s| *s == this.model.samples)
                    .unwrap_or(1);
                this.model.samples = [9usize, 15, 25, 35, 45, 55][(i + 1).min(5)];
                cx.notify();
            }),
        ));
        groups.push(group("View", vg));

        // Display
        let mut dg: Vec<AnyElement> = Vec::new();
        let color = self.model.color;
        dg.push(toggle("Phase colors", color, cx.listener(|this, _e, _, cx| {
            this.model.color = !this.model.color;
            cx.notify();
        })));
        let stopped = self.model.stopped;
        dg.push(toggle("Stopped", stopped, cx.listener(|this, _e, _, cx| {
            this.model.stopped = !this.model.stopped;
            cx.notify();
        })));
        let cubic = self.model.cubic;
        dg.push(toggle("Cubic f", cubic, cx.listener(|this, _e, _, cx| {
            this.model.cubic = !this.model.cubic;
            if this.model.l_choice == 3 {
                this.model.orbital_changed();
            }
            cx.notify();
        })));
        groups.push(group("Display", dg));

        // Sliders
        let mut sg: Vec<AnyElement> = Vec::new();
        sg.push(row(
            "speed",
            format!("{:.0}", self.model.speed),
            cx.listener(|this, _e, _, cx| {
                this.model.speed = (this.model.speed - 5.0).max(1.0);
                cx.notify();
            }),
            cx.listener(|this, _e, _, cx| {
                this.model.speed = (this.model.speed + 5.0).min(180.0);
                cx.notify();
            }),
        ));
        sg.push(row(
            "bright",
            self.model.brightness_bar.to_string(),
            cx.listener(|this, _e, _, cx| {
                this.model.user_bright_mult /= 1.15;
                cx.notify();
            }),
            cx.listener(|this, _e, _, cx| {
                this.model.user_bright_mult *= 1.15;
                cx.notify();
            }),
        ));
        sg.push(row(
            "resolution",
            self.model.resolution.to_string(),
            cx.listener(|this, _e, _, cx| {
                this.model.resolution = (this.model.resolution - 10).max(20);
                cx.notify();
            }),
            cx.listener(|this, _e, _, cx| {
                this.model.resolution = (this.model.resolution + 10).min(300);
                cx.notify();
            }),
        ));
        sg.push(row(
            "scale",
            self.model.scale_bar.to_string(),
            cx.listener(|this, _e, _, cx| {
                this.model.scale_bar = (this.model.scale_bar - 5).max(5);
                this.model.manual_scale = true;
                cx.notify();
            }),
            cx.listener(|this, _e, _, cx| {
                this.model.scale_bar = (this.model.scale_bar + 5).min(1620);
                this.model.manual_scale = true;
                cx.notify();
            }),
        ));
        groups.push(group("Render", sg));

        // Phasors (combination views)
        if !single {
            let mut pg: Vec<AnyElement> = Vec::new();
            for (i, p) in self.model.phasors.iter().enumerate() {
                let mag = match p.state {
                    PhasorState::Basis(idx) => self.model.states[idx].mag(),
                    PhasorState::Derived { basis, idx } => {
                        self.model.bases[basis].alt_states[idx].mag()
                    }
                };
                let selected = self.model.selected_phasor == Some(i);
                pg.push(
                    div()
                        .id(("ph", i))
                        .size(px(22.0))
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(if selected { rgb(0xccaa00) } else { rgb(0x2c2c34) })
                        .bg(rgba(0xffffff00 | ((0.15 + 0.85 * mag.min(1.0)) * 255.0) as u32))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _e, _, cx| {
                            this.model.selected_phasor = Some(i);
                            this.model.selected_state = Some(match this.model.phasors[i].state {
                                PhasorState::Basis(idx) => Sel::Basis(idx),
                                PhasorState::Derived { basis, idx } => {
                                    Sel::Derived { basis, idx }
                                }
                            });
                            this.model.edit_mag_click();
                            cx.notify();
                        }))
                        .into_any(),
                );
            }
            groups.push(group(
                "States",
                vec![div().flex().flex_wrap().gap(px(4.0)).children(pg).into_any()],
            ));
        }

        // Buttons
        let buttons: Vec<AnyElement> = vec![
            div()
                .id("clear")
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(3.0))
                .bg(rgb(0x16161c))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x22222c)))
                .child("Clear")
                .on_click(cx.listener(|this, _e, _, cx| {
                    this.model.do_clear();
                    this.model.selected_state = None;
                    this.model.rebuild_phasors();
                    cx.notify();
                }))
                .into_any(),
            div()
                .id("normalize")
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(3.0))
                .bg(rgb(0x16161c))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x22222c)))
                .child("Normalize")
                .on_click(cx.listener(|this, _e, _, cx| {
                    this.model.normalize();
                    cx.notify();
                }))
                .into_any(),
            div()
                .id("maximize")
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(3.0))
                .bg(rgb(0x16161c))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x22222c)))
                .child("Maximize")
                .on_click(cx.listener(|this, _e, _, cx| {
                    this.model.maximize();
                    cx.notify();
                }))
                .into_any(),
        ];
        groups.push(group("Actions", buttons));

        // ---------- main view ----------
        let bounds_cell = self.view_bounds.clone();
        let image_for_paint = image.clone();
        let view_area = div()
            .id("view3d")
            .relative()
            .flex_grow()
            .overflow_hidden()
            .bg(rgb(0x000000))
            .cursor_pointer()
            .child(
                canvas(
                    move |bounds, _, _| {
                        bounds_cell.set(Some(bounds));
                    },
                    move |bounds, _, window, _| {
                        window
                            .paint_image(bounds, Corners::default(), image_for_paint.clone(), 0, false)
                            .ok();
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .absolute()
                    .right(px(8.0))
                    .bottom(px(6.0))
                    .text_size(px(10.0))
                    .text_color(rgb(0x777777))
                    .child(format!(
                        "n={} l={} m={}  {} fps  scale={}  bright={}",
                        self.model.n_choice,
                        self.model.l_choice,
                        self.model.m_choice,
                        self.fps,
                        self.model.scale_bar,
                        self.model.brightness_bar
                    )),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, _, _cx| {
                    this.pressed = true;
                    this.mouse = e.position;
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if this.pressed {
                    this.drag(e.position);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _e: &MouseUpEvent, _, _cx| {
                    this.pressed = false;
                }),
            );

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x060608))
            .text_color(rgb(0xd6d6dc))
            .text_size(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_grow()
                    .child(
                        div()
                            .w(px(SIDEBAR))
                            .h_full()
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .bg(rgb(0x0d0d11))
                            .border_r_1()
                            .border_color(rgb(0x222228))
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(10.0))
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .text_color(rgb(0x8fd0c0))
                                            .child("qmatom"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(rgb(0x5a5a66))
                                            .child("hydrogen orbital viewer"),
                                    ),
                            )
                            .children(groups),
                    )
                    .child(view_area),
            )
    }
}

fn main() {
    env_logger::init();
    Application::new().run(|cx: &mut App| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(40.0), px(40.0)),
                size(px(1120.0), px(760.0)),
            ))),
            ..Default::default()
        };
        cx.open_window(options, |_window, cx| cx.new(|_cx| Qmatom::new()))
            .expect("failed to open window");
    });
}
