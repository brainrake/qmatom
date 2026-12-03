// WebGL2 renderer: pass 1 raytraces the orbital at grid resolution into an
// offscreen texture; pass 2 upscales it. A 2D overlay draws axes / cube /
// labels via the ported map3d.

use qmatom_core::model::{
    Model, MODE_ANGLE, MODE_ROTATE_X, MODE_ROTATE_Y, MODE_ROTATE_Z, MODE_SLICE,
    SLICE_NONE, SLICE_X, SLICE_Z,
};
use js_sys::Float32Array;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, PointerEvent, WebGl2RenderingContext as Gl,
    WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlTexture, WebGlUniformLocation,
};

const VIEW_DIST: f64 = 12.0;
const ZOOM: f64 = 16.55;
const ZOOM_SLICED: f64 = 8.0;

const RAY_VERT: &str = include_str!("../shader/ray.vert");
const RAY_FRAG: &str = include_str!("../shader/ray.frag");
const COPY_VERT: &str = include_str!("../shader/copy.vert");
const COPY_FRAG: &str = include_str!("../shader/copy.frag");

pub struct Renderer {
    gl: Gl,
    canvas: HtmlCanvasElement,
    overlay: CanvasRenderingContext2d,
    ray: WebGlProgram,
    copy: WebGlProgram,
    fbo: WebGlFramebuffer,
    tex: WebGlTexture,
    quad: WebGlBuffer,
    tex_w: i32,
    tex_h: i32,
    // uniform locations, keyed by name
    locs: HashMap<String, Option<WebGlUniformLocation>>,
    copy_loc: Option<WebGlUniformLocation>,

    pub rot: [f64; 9],
    pub last_x_rot: f64,
    pub last_y_rot: f64,
    pub dragging: bool,
    model: Rc<RefCell<Model>>,
    _closures: Vec<Closure<dyn FnMut(PointerEvent)>>,
}

fn canvas(id: &str) -> HtmlCanvasElement {
    web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .get_element_by_id(id)
        .unwrap()
        .dyn_into::<HtmlCanvasElement>()
        .unwrap()
}

impl Renderer {
    pub fn new(model: Rc<RefCell<Model>>) -> Self {
        let canvas_el = canvas("gl3d");
        let overlay_canvas = canvas("ov3d");
        let gl: Gl = canvas_el
            .get_context("webgl2")
            .unwrap()
            .unwrap()
            .dyn_into()
            .unwrap();
        let overlay = overlay_canvas
            .get_context("2d")
            .unwrap()
            .unwrap()
            .dyn_into::<CanvasRenderingContext2d>()
            .unwrap();

        let ray = Self::make_program(&gl, RAY_VERT, RAY_FRAG);
        let copy = Self::make_program(&gl, COPY_VERT, COPY_FRAG);

        let mut locs = HashMap::new();
        for name in [
            "uRes", "uCam", "uDirX", "uDirY", "uDirZ", "uRadius", "uRhoScale", "uArayX",
            "uArayY", "uColorMult", "uSamples", "uColor", "uSliced", "uSliceAxis",
            "uSliceVal", "uStateCount", "uStateA", "uStateB",
        ] {
            locs.insert(name.to_string(), gl.get_uniform_location(&ray, name));
        }
        let copy_loc = gl.get_uniform_location(&copy, "uTex");

        let quad = gl.create_buffer().unwrap();
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&quad));
        let quad_data = Float32Array::from(&[-1.0f32, -1.0, 3.0, -1.0, -1.0, 3.0][..]);
        gl.buffer_data_with_array_buffer_view(
            Gl::ARRAY_BUFFER,
            quad_data.as_ref(),
            Gl::STATIC_DRAW,
        );

        let fbo = gl.create_framebuffer().unwrap();
        let tex = gl.create_texture().unwrap();

        let mut r = Renderer {
            gl,
            canvas: canvas_el,
            overlay,
            ray,
            copy,
            fbo,
            tex,
            quad,
            tex_w: 0,
            tex_h: 0,
            locs,
            copy_loc,
            rot: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            last_x_rot: 0.0,
            last_y_rot: 0.0,
            dragging: false,
            model,
            _closures: Vec::new(),
        };
        r.rotate(0.0, -std::f64::consts::FRAC_PI_2);
        r
    }

    fn make_program(gl: &Gl, vs: &str, fs: &str) -> WebGlProgram {
        let compile = |type_: u32, src: &str| -> web_sys::WebGlShader {
            let sh = gl.create_shader(type_).unwrap();
            gl.shader_source(&sh, src);
            gl.compile_shader(&sh);
            if gl
                .get_shader_parameter(&sh, Gl::COMPILE_STATUS)
                .as_bool()
                != Some(true)
            {
                let log = gl.get_shader_info_log(&sh).unwrap_or_default();
                web_sys::console::error_1(&JsValue::from_str(&format!(
                    "shader compile error: {log}"
                )));
            }
            sh
        };
        let prog = gl.create_program().unwrap();
        gl.attach_shader(&prog, &compile(Gl::VERTEX_SHADER, vs));
        gl.attach_shader(&prog, &compile(Gl::FRAGMENT_SHADER, fs));
        gl.link_program(&prog);
        if gl.get_program_parameter(&prog, Gl::LINK_STATUS).as_bool() != Some(true) {
            let log = gl.get_program_info_log(&prog).unwrap_or_default();
            web_sys::console::error_1(&JsValue::from_str(&format!("link error: {log}")));
        }
        prog
    }

    // port of Java rotate(angle1, angle2): angle1 about y, angle2 about x
    pub fn rotate(&mut self, angle1: f64, angle2: f64) {
        let (r1c, r1s) = (angle1.cos(), angle1.sin());
        let (r2c, r2s) = (angle2.cos(), angle2.sin());
        // same element order as AtomViewer.java: m2[i + 3j] is row i, column j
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
        // storage: rot[j][i] in column-major layout rot[i + 3j]; same formula as Java
        let m1 = self.rot;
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
        self.rot = r;
    }

    fn loc(&self, name: &str) -> Option<&WebGlUniformLocation> {
        self.locs.get(name).and_then(|o| o.as_ref())
    }

    fn ensure_grid(&mut self, w: i32, h: i32) {
        if w == self.tex_w && h == self.tex_h {
            return;
        }
        self.tex_w = w;
        self.tex_h = h;
        let gl = &self.gl;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.tex));
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA as i32,
            w,
            h,
            0,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            None,
        )
        .unwrap();
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&self.fbo));
        gl.framebuffer_texture_2d(
            Gl::FRAMEBUFFER,
            Gl::COLOR_ATTACHMENT0,
            Gl::TEXTURE_2D,
            Some(&self.tex),
            0,
        );
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
    }

    pub fn render(&mut self, canvas_w: i32, canvas_h: i32, grid: i32) {
        let m = self.model_snapshot();
        let gl = self.gl.clone();
        let grid = grid.max(2);
        self.ensure_grid(grid, grid);

        let zoom = if m.slice_sel != SLICE_NONE { ZOOM_SLICED } else { ZOOM };
        let izoom = 1.0 / zoom;
        let aratio = canvas_w as f64 / canvas_h as f64;
        let (mut aratiox, mut aratioy) = (izoom, izoom);
        if aratio < 1.0 {
            aratioy /= aratio;
        } else {
            aratiox *= aratio;
        }

        let camx = VIEW_DIST * self.rot[2];
        let camy = VIEW_DIST * self.rot[5];
        let camz = VIEW_DIST * self.rot[8];
        let bound_view = m.bound * (2.0 / m.scale_bar as f64);

        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&self.fbo));
        gl.viewport(0, 0, grid, grid);
        gl.use_program(Some(&self.ray));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.quad));
        let a_pos = gl.get_attrib_location(&self.ray, "aPos");
        gl.enable_vertex_attrib_array(a_pos as u32);
        gl.vertex_attrib_pointer_with_i32(a_pos as u32, 2, Gl::FLOAT, false, 0, 0);
        gl.disable(Gl::BLEND);

        gl.uniform2f(self.loc("uRes"), grid as f32, grid as f32);
        gl.uniform3f(self.loc("uCam"), camx as f32, camy as f32, camz as f32);
        // rotation as basis vectors: Java dir = vx*col0 + vy*col1 - col2
        gl.uniform3f(
            self.loc("uDirX"),
            self.rot[0] as f32,
            self.rot[3] as f32,
            self.rot[6] as f32,
        );
        gl.uniform3f(
            self.loc("uDirY"),
            self.rot[1] as f32,
            self.rot[4] as f32,
            self.rot[7] as f32,
        );
        gl.uniform3f(
            self.loc("uDirZ"),
            self.rot[2] as f32,
            self.rot[5] as f32,
            self.rot[8] as f32,
        );
        gl.uniform1f(self.loc("uRadius"), bound_view as f32);
        gl.uniform1f(self.loc("uRhoScale"), m.scale_bar as f32 / 2.0);
        gl.uniform1f(self.loc("uArayX"), aratiox as f32);
        gl.uniform1f(self.loc("uArayY"), aratioy as f32);
        gl.uniform1f(self.loc("uColorMult"), m.color_mult as f32);
        gl.uniform1f(self.loc("uSamples"), m.samples as f32);
        gl.uniform1i(self.loc("uColor"), m.color as i32);
        gl.uniform1i(self.loc("uSliced"), (m.slice_sel != SLICE_NONE) as i32);
        gl.uniform1i(self.loc("uSliceAxis"), m.slice_sel as i32 - 1);
        gl.uniform1f(self.loc("uSliceVal"), m.slice_val as f32);
        gl.uniform1i(self.loc("uStateCount"), m.shader.len().min(48) as i32);

        let mut a = vec![0f32; 48 * 4];
        let mut b = vec![0f32; 48 * 4];
        for (i, s) in m.shader.iter().take(48).enumerate() {
            a[i * 4] = s.n;
            a[i * 4 + 1] = s.l;
            a[i * 4 + 2] = s.m;
            a[i * 4 + 3] = s.f1;
            b[i * 4] = s.f2;
            b[i * 4 + 1] = s.f3;
            b[i * 4 + 2] = s.f4;
        }
        gl.uniform4fv_with_f32_array(self.loc("uStateA"), &a);
        gl.uniform4fv_with_f32_array(self.loc("uStateB"), &b);
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);

        // pass 2: upscale to screen
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.viewport(0, 0, canvas_w, canvas_h);
        gl.use_program(Some(&self.copy));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.quad));
        let a_pos = gl.get_attrib_location(&self.copy, "aPos");
        gl.enable_vertex_attrib_array(a_pos as u32);
        gl.vertex_attrib_pointer_with_i32(a_pos as u32, 2, Gl::FLOAT, false, 0, 0);
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.tex));
        gl.uniform1i(self.copy_loc.as_ref(), 0);
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    }

    /// Snapshot of the parts of the model needed for one frame.
    fn model_snapshot(&self) -> Snapshot {
        let m = self.model.borrow();
        Snapshot {
            shader: m.shader_states(),
            bound: m.bound_radius(),
            scale_bar: m.scale_bar,
            color_mult: m.color_mult,
            samples: m.samples,
            color: m.color,
            slice_sel: m.slice_sel,
            slice_val: m.slice_val,
            selected: m.selected_state.map(|s| match s {
                qmatom_core::model::Sel::Basis(idx) => {
                    let st = &m.states[idx];
                    format!("n = {}, l = {}, m = {}", st.n, st.l, st.m)
                }
                qmatom_core::model::Sel::Derived { basis, idx } => {
                    m.bases[basis].alt_states[idx].text.clone()
                }
            }),
            dimensions: m.dimensions,
            axes: m.axes_view,
        }
    }

    // ---------- overlay ----------
    pub fn draw_overlay(&mut self, canvas_w: i32, canvas_h: i32) {
        self.canvas.set_width(canvas_w as u32);
        self.canvas.set_height(canvas_h as u32);
        if let Some(ov) = self.overlay.canvas() {
            ov.set_width(canvas_w as u32);
            ov.set_height(canvas_h as u32);
        }
        let g = &self.overlay;
        g.clear_rect(0.0, 0.0, canvas_w as f64, canvas_h as f64);
        let snap = self.model_snapshot();
        let zoom = if snap.slice_sel != SLICE_NONE { ZOOM_SLICED } else { ZOOM };
        if snap.slice_sel != SLICE_NONE {
            self.draw_cube(g, canvas_w as f64, canvas_h as f64, zoom, false);
        }
        if snap.axes {
            self.draw_axes(g, canvas_w as f64, canvas_h as f64, zoom);
        }
        g.set_fill_style_str("#ff0");
        g.set_font("12px ui-monospace, monospace");
        let label = if let Some(text) = snap.selected {
            text
        } else if snap.dimensions {
            let xp = self.get_scaler(canvas_w as f64, canvas_h as f64, zoom);
            let pm = (canvas_w as f64 * xp * 52.9463).round();
            format!("Screen width = {} pm", pm as i64)
        } else {
            String::new()
        };
        if !label.is_empty() {
            if let Ok(metrics) = g.measure_text(&label) {
                let w = metrics.width();
                g.fill_text(&label, (canvas_w as f64 - w) / 2.0, canvas_h as f64 - 6.0)
                    .ok();
            }
        }
    }

    pub fn map3d(&self, x: f64, y: f64, z: f64, vw: f64, vh: f64, zoom: f64) -> (f64, f64) {
        let r = &self.rot;
        let realx = x * r[0] + y * r[3] + z * r[6];
        let realy = x * r[1] + y * r[4] + z * r[7];
        let realz = VIEW_DIST - (x * r[2] + y * r[5] + z * r[8]);
        let mut scalex = vw * zoom / 2.0;
        let mut scaley = vh * zoom / 2.0;
        let aratio = vw / vh;
        if aratio < 1.0 {
            scaley *= aratio;
        } else {
            scalex /= aratio;
        }
        (
            vw / 2.0 + scalex * realx / realz,
            vh / 2.0 - scaley * realy / realz,
        )
    }

    pub fn get_scaler(&self, vw: f64, vh: f64, zoom: f64) -> f64 {
        let mut scalex = vw * zoom / 2.0;
        let mut scaley = vh * zoom / 2.0;
        let aratio = vw / vh;
        if aratio < 1.0 {
            scaley *= aratio;
        } else {
            scalex /= aratio;
        }
        let _ = scaley;
        let mut xp = 2.0 * scalex / VIEW_DIST;
        let mult = self.model.borrow().scale_bar as f64 / 50.0;
        xp /= 50.0 * mult;
        1.0 / xp
    }

    fn arrow(&self, g: &CanvasRenderingContext2d, text: &str, x1: f64, y1: f64, x2: f64, y2: f64) {
        let l = ((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt();
        let as_ = 8.0;
        if l > as_ / 2.0 {
            let hatx = (x2 - x1) / l;
            let haty = (y2 - y1) / l;
            g.begin_path();
            g.move_to(x2, y2);
            g.line_to(haty * as_ - hatx * as_ + x2, -hatx * as_ - haty * as_ + y2);
            g.move_to(x2, y2);
            g.line_to(-haty * as_ - hatx * as_ + x2, hatx * as_ - haty * as_ + y2);
            g.stroke();
            if !text.is_empty() {
                g.set_font("11px ui-monospace, monospace");
                g.fill_text(text, x2 + hatx * 10.0, y2 + haty * 10.0).ok();
            }
        }
    }

    fn draw_axes(&self, g: &CanvasRenderingContext2d, vw: f64, vh: f64, zoom: f64) {
        g.set_stroke_style_str("#fff");
        g.set_fill_style_str("#fff");
        let (x0, y0) = self.map3d(0.0, 0.0, 0.0, vw, vh, zoom);
        for (i, c) in ["x", "y", "z"].iter().enumerate() {
            let mut p = [0.0f64; 3];
            p[i] = 0.5;
            let (x1, y1) = self.map3d(p[0], p[1], p[2], vw, vh, zoom);
            self.arrow(g, c, x0, y0, x1, y1);
        }
    }

    fn visible_face(&self, nx: f64, ny: f64, nz: f64) -> bool {
        let vx = VIEW_DIST * self.rot[2];
        let vy = VIEW_DIST * self.rot[5];
        let vz = VIEW_DIST * self.rot[8];
        (nx - vx) * nx + (ny - vy) * ny + (nz - vz) * nz < 0.0
    }

    fn compute_face(b: usize, n: usize, pts: &mut [f64; 3]) {
        let a = b >> 1;
        pts[a] = if (b & 1) == 0 { -1.0 } else { 1.0 };
        let mut n = n;
        for i in 0..3 {
            if i == a {
                continue;
            }
            pts[i] = if ((n >> 1) ^ (n & 1)) == 0 { -1.0 } else { 1.0 };
            n >>= 1;
        }
    }

    fn draw_cube(
        &self,
        g: &CanvasRenderingContext2d,
        vw: f64,
        vh: f64,
        zoom: f64,
        draw_all: bool,
    ) {
        let m = self.model.borrow();
        let slice = m.slice_sel;
        let slice_val = m.slice_val;
        for i in 0..6usize {
            let nx = if i == 0 { -1.0 } else if i == 1 { 1.0 } else { 0.0 };
            let ny = if i == 2 { -1.0 } else if i == 3 { 1.0 } else { 0.0 };
            let nz = if i == 4 { -1.0 } else if i == 5 { 1.0 } else { 0.0 };
            if !draw_all && !self.visible_face(nx, ny, nz) {
                continue;
            }
            g.set_stroke_style_str("#888");
            g.begin_path();
            let mut pts = [0.0f64; 3];
            for n in 0..4usize {
                Self::compute_face(i, n, &mut pts);
                let (sx, sy) = self.map3d(pts[0], pts[1], pts[2], vw, vh, zoom);
                if n == 0 {
                    g.move_to(sx, sy);
                } else {
                    g.line_to(sx, sy);
                }
            }
            g.close_path();
            g.stroke();
            if slice != SLICE_NONE && (i / 2) as i32 != slice as i32 - SLICE_X as i32 {
                g.set_stroke_style_str("#ff0");
                let axis = slice - 1;
                Self::compute_face(i, 0, &mut pts);
                pts[axis] = slice_val;
                let (sx0, sy0) = self.map3d(pts[0], pts[1], pts[2], vw, vh, zoom);
                Self::compute_face(i, 2, &mut pts);
                pts[axis] = slice_val;
                let (sx1, sy1) = self.map3d(pts[0], pts[1], pts[2], vw, vh, zoom);
                g.begin_path();
                g.move_to(sx0, sy0);
                g.line_to(sx1, sy1);
                g.stroke();
            }
        }
        let _ = SLICE_Z;
    }

    // ---------- interaction ----------
    pub fn bind_pointer(
        me: Rc<RefCell<Renderer>>,
        model: Rc<RefCell<Model>>,
        closures: &mut Vec<Closure<dyn FnMut(PointerEvent)>>,
    ) {
        let container = {
            let r = me.borrow();
            r.canvas.parent_element().unwrap()
        };
        // drag state shared between the three closures
        let drag = Rc::new(RefCell::new((0.0f64, 0.0f64)));

        let (me_d, model_d, drag_d) = (me.clone(), model.clone(), drag.clone());
        let on_down = Closure::<dyn FnMut(PointerEvent)>::new(move |e: PointerEvent| {
            {
                let mut r = me_d.borrow_mut();
                r.dragging = true;
                r.last_x_rot = 0.0;
                r.last_y_rot = 0.0;
            }
            let r = me_d.borrow();
            let rect = r.canvas.get_bounding_client_rect();
            let (x, y) = (e.client_x() as f64 - rect.x(), e.client_y() as f64 - rect.y());
            drop(r);
            *drag_d.borrow_mut() = (x, y);
            model_d.borrow_mut().changing_derived_states = false;
        });
        container
            .add_event_listener_with_callback("pointerdown", on_down.as_ref().unchecked_ref())
            .ok();
        closures.push(on_down);

        let (me_m, model_m, drag_m) = (me.clone(), model.clone(), drag.clone());
        let on_move = Closure::<dyn FnMut(PointerEvent)>::new(move |e: PointerEvent| {
            if !me_m.borrow().dragging {
                return;
            }
            let (dx0, dy0) = *drag_m.borrow();
            let (x, y) = {
                let r = me_m.borrow();
                let rect = r.canvas.get_bounding_client_rect();
                (e.client_x() as f64 - rect.x(), e.client_y() as f64 - rect.y())
            };
            let (xo, yo) = (dx0 - x, dy0 - y);
            let mode = model_m.borrow().mouse_mode;
            match mode {
                m if m == MODE_ANGLE => {
                    let mut r = me_m.borrow_mut();
                    r.last_x_rot = xo / 40.0;
                    r.last_y_rot = -yo / 40.0;
                    let lr = (r.last_x_rot * r.last_x_rot + r.last_y_rot * r.last_y_rot).sqrt();
                    if lr > 0.06 {
                        r.last_x_rot /= lr / 0.06;
                        r.last_y_rot /= lr / 0.06;
                    }
                    let (a, b) = (r.last_x_rot, r.last_y_rot);
                    r.rotate(a, b);
                }
                m if m == MODE_ROTATE_X => {
                    model_m.borrow_mut().rotate_pattern_xy((xo + yo) / 40.0, true);
                }
                m if m == MODE_ROTATE_Y => {
                    model_m.borrow_mut().rotate_pattern_xy((xo + yo) / 40.0, false);
                }
                m if m == MODE_ROTATE_Z => {
                    model_m.borrow_mut().rotate_pattern_z((xo + yo) / 40.0);
                }
                m if m == MODE_SLICE => {
                    Renderer::move_slice(&me_m, &model_m, x, y);
                }
                _ => {}
            }
            *drag_m.borrow_mut() = (x, y);
        });
        container
            .add_event_listener_with_callback("pointermove", on_move.as_ref().unchecked_ref())
            .ok();
        closures.push(on_move);

        let (me_u, model_u) = (me.clone(), model.clone());
        let on_up = Closure::<dyn FnMut(PointerEvent)>::new(move |_e: PointerEvent| {
            me_u.borrow_mut().dragging = false;
            model_u.borrow_mut().changing_derived_states = false;
        });
        container
            .add_event_listener_with_callback("pointerup", on_up.as_ref().unchecked_ref())
            .ok();
        closures.push(on_up);
    }

    pub fn move_slice(me: &Rc<RefCell<Renderer>>, model: &Rc<RefCell<Model>>, x: f64, y: f64) {
        let (vw, vh, zoom, rot) = {
            let r = me.borrow();
            let m = model.borrow();
            (
                r.canvas.width() as f64,
                r.canvas.height() as f64,
                if m.slice_sel != SLICE_NONE { ZOOM_SLICED } else { ZOOM },
                r.rot,
            )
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
        let mx = VIEW_DIST * rot[2];
        let my = VIEW_DIST * rot[5];
        let mz = VIEW_DIST * rot[8];
        let mvx = vx0 * rot[0] + vy0 * rot[1] - rot[2];
        let mvy = vx0 * rot[3] + vy0 * rot[4] - rot[5];
        let mvz = vx0 * rot[6] + vy0 * rot[7] - rot[8];
        let mut m = model.borrow_mut();
        let axis = m.slice_sel.saturating_sub(1);
        let mut n = [0.0f64; 3];
        n[axis] = 1.0;
        let mut pp = [0.0f64; 3];
        pp[axis] = m.slice_val;
        let t = ((pp[0] - mx) * n[0] + (pp[1] - my) * n[1] + (pp[2] - mz) * n[2])
            / (n[0] * mvx + n[1] * mvy + n[2] * mvz);
        m.slice_val = (mx + mvx * t).clamp(-0.99, 0.99);
    }

    pub fn step_inertia(&mut self, frame_inc: f64) {
        if self.dragging {
            self.last_x_rot = 0.0;
            self.last_y_rot = 0.0;
        } else if self.last_x_rot != 0.0 || self.last_y_rot != 0.0 {
            let ts = frame_inc / 20.0;
            let (a, b) = (self.last_x_rot * ts, self.last_y_rot * ts);
            self.rotate(a, b);
        }
    }

}

struct Snapshot {
    shader: Vec<qmatom_core::model::ShaderState>,
    bound: f64,
    scale_bar: i32,
    color_mult: f64,
    samples: usize,
    color: bool,
    slice_sel: usize,
    slice_val: f64,
    selected: Option<String>,
    dimensions: bool,
    axes: bool,
}
