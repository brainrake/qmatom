//! GPU raytracer: compiles the shared GLSL (../shaders/ray.*) with the
//! context eframe gives us (GL on desktop, WebGL2 in the browser).

use glow::HasContext;
use qmatom_core::model::{Model, SLICE_NONE};
use std::sync::Arc;

pub const VIEW_DIST: f64 = 12.0;
pub const ZOOM: f64 = 16.55;
pub const ZOOM_SLICED: f64 = 8.0;

const RAY_VERT: &str = include_str!("../../shaders/ray.vert");
const RAY_FRAG: &str = include_str!("../../shaders/ray.frag");

pub struct GlRenderer {
    program: glow::Program,
    vao: glow::VertexArray,
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    locs: Vec<(&'static str, Option<glow::UniformLocation>)>,
    size: (i32, i32),
    rgba: Vec<u8>,
}

impl GlRenderer {
    pub fn new(gl: &glow::Context) -> Option<Self> {
        unsafe {
            let vs = compile(gl, glow::VERTEX_SHADER, RAY_VERT)?;
            let fs = compile(gl, glow::FRAGMENT_SHADER, RAY_FRAG)?;
            let program = gl.create_program().ok()?;
            gl.attach_shader(program, vs);
            gl.attach_shader(program, fs);
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                log::error!("link error: {}", gl.get_program_info_log(program));
                return None;
            }
            gl.delete_shader(vs);
            gl.delete_shader(fs);

            let vao = gl.create_vertex_array().ok()?;
            gl.bind_vertex_array(Some(vao));
            let vbo = gl.create_buffer().ok()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let verts: [f32; 6] = [-1.0, -1.0, 3.0, -1.0, -1.0, 3.0];
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                std::slice::from_raw_parts(
                    verts.as_ptr() as *const u8,
                    std::mem::size_of_val(&verts),
                ),
                glow::STATIC_DRAW,
            );
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);

            let names = [
                "uRes",
                "uCam",
                "uDirX",
                "uDirY",
                "uDirZ",
                "uRadius",
                "uRhoScale",
                "uArayX",
                "uArayY",
                "uColorMult",
                "uSamples",
                "uColor",
                "uSliced",
                "uOffset",
                "uSliceAxis",
                "uSliceVal",
                "uStateCount",
                "uStateA",
                "uStateB",
            ];
            let locs = names
                .iter()
                .map(|n| (*n, gl.get_uniform_location(program, n)))
                .collect();

            Some(Self {
                program,
                vao,
                fbo: gl.create_framebuffer().ok()?,
                tex: gl.create_texture().ok()?,
                locs,
                size: (0, 0),
                rgba: Vec::new(),
            })
        }
    }

    fn loc(&self, name: &str) -> Option<&glow::UniformLocation> {
        self.locs
            .iter()
            .find(|(n, _)| *n == name)
            .and_then(|(_, l)| l.as_ref())
    }

    fn ensure_size(&mut self, gl: &glow::Context, w: i32, h: i32) {
        if self.size == (w, h) {
            return;
        }
        self.size = (w, h);
        self.rgba.resize((w * h * 4) as usize, 0);
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                w,
                h,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(self.tex),
                0,
            );
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                log::error!("fbo incomplete");
            }
        }
    }

    /// Renders one frame; returns top-down RGBA pixels.
    pub fn render(
        &mut self,
        gl: &glow::Context,
        m: &Model,
        rot: &[f64; 9],
        w: i32,
        h: i32,
    ) -> &[u8] {
        self.ensure_size(gl, w, h);
        let states = m.shader_states();
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            self.draw(gl, m, rot, 0, 0, w, h, &states);
            gl.read_pixels(
                0,
                0,
                w,
                h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut self.rgba)),
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        self.flip(w, h)
    }

    /// Renders one tile per component side by side ("show components").
    pub fn render_tiles(
        &mut self,
        gl: &glow::Context,
        m: &Model,
        rot: &[f64; 9],
        w: i32,
        h: i32,
        comps: &[Vec<qmatom_core::model::ShaderState>],
    ) -> &[u8] {
        self.ensure_size(gl, w, h);
        let n = comps.len().max(1) as i32;
        let tw = (w / n).max(1);
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            for (i, states) in comps.iter().enumerate() {
                let x0 = i as i32 * tw;
                self.draw(gl, m, rot, x0, 0, tw, h, states);
            }
            gl.read_pixels(
                0,
                0,
                w,
                h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut self.rgba)),
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        self.flip(w, h)
    }

    /// Main atom in the view with the per-component tiles in a bottom strip.
    pub fn render_main_with_strip(
        &mut self,
        gl: &glow::Context,
        m: &Model,
        rot: &[f64; 9],
        w: i32,
        h: i32,
        comps: &[Vec<qmatom_core::model::ShaderState>],
    ) -> &[u8] {
        self.ensure_size(gl, w, h);
        let strip = ((h as f32 * 0.3) as i32).max(24).min(h / 2);
        let main_h = (h - strip).max(1);
        let n = comps.len().max(1) as i32;
        let tw = (w / n).max(1);
        let states = m.shader_states();
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            // GL origin is bottom-left: y=0 is the bottom strip, the main atom
            // occupies everything above it
            self.draw(gl, m, rot, 0, strip, w, main_h, &states);
            for (i, cs) in comps.iter().enumerate() {
                self.draw(gl, m, rot, i as i32 * tw, 0, tw, strip, cs);
            }
            gl.read_pixels(
                0,
                0,
                w,
                h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut self.rgba)),
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        self.flip(w, h)
    }

    fn flip(&mut self, w: i32, h: i32) -> &[u8] {
        // GL rows are bottom-up; flip into a packed top-down buffer.
        let stride = (w * 4) as usize;
        let mut out = vec![0u8; self.rgba.len()];
        for y in 0..h as usize {
            let src = &self.rgba[y * stride..][..stride];
            out[(h as usize - 1 - y) * stride..][..stride].copy_from_slice(src);
        }
        self.rgba = out;
        &self.rgba
    }

    /// One draw call into the FBO viewport (x0, y0, w, h) for the given states.
    fn draw(
        &self,
        gl: &glow::Context,
        m: &Model,
        rot: &[f64; 9],
        x0: i32,
        y0: i32,
        w: i32,
        h: i32,
        states: &[qmatom_core::model::ShaderState],
    ) {
        let zoom = if m.slice_sel != SLICE_NONE {
            ZOOM_SLICED
        } else {
            ZOOM
        };
        let izoom = 1.0 / zoom;
        let bound_view = m.bound_radius() * 2.0 / m.scale_bar as f64;
        let cam = [
            (VIEW_DIST * rot[2]) as f32,
            (VIEW_DIST * rot[5]) as f32,
            (VIEW_DIST * rot[8]) as f32,
        ];
        let (dx, dy, dz) = (
            [rot[0] as f32, rot[3] as f32, rot[6] as f32],
            [rot[1] as f32, rot[4] as f32, rot[7] as f32],
            [rot[2] as f32, rot[5] as f32, rot[8] as f32],
        );
        unsafe {
            gl.viewport(x0, y0, w, h);
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.disable(glow::BLEND);
            gl.uniform_2_f32(self.loc("uRes"), w as f32, h as f32);
            gl.uniform_2_f32(self.loc("uOffset"), x0 as f32, y0 as f32);
            gl.uniform_3_f32(self.loc("uCam"), cam[0], cam[1], cam[2]);
            gl.uniform_3_f32(self.loc("uDirX"), dx[0], dx[1], dx[2]);
            gl.uniform_3_f32(self.loc("uDirY"), dy[0], dy[1], dy[2]);
            gl.uniform_3_f32(self.loc("uDirZ"), dz[0], dz[1], dz[2]);
            gl.uniform_1_f32(self.loc("uRadius"), bound_view as f32);
            gl.uniform_1_f32(self.loc("uRhoScale"), m.scale_bar as f32 / 2.0);
            // preserve aspect: scale the horizontal field of view by the
            // tile aspect so world units per pixel are equal in x and y
            let aratio = w as f64 / h as f64;
            gl.uniform_1_f32(self.loc("uArayX"), (izoom * aratio) as f32);
            gl.uniform_1_f32(self.loc("uArayY"), izoom as f32);
            gl.uniform_1_f32(self.loc("uColorMult"), m.color_mult as f32);
            gl.uniform_1_f32(self.loc("uSamples"), m.samples as f32);
            gl.uniform_1_i32(self.loc("uColor"), m.color as i32);
            gl.uniform_1_i32(self.loc("uSliced"), (m.slice_sel != SLICE_NONE) as i32);
            gl.uniform_1_i32(self.loc("uSliceAxis"), m.slice_sel as i32 - 1);
            gl.uniform_1_f32(self.loc("uSliceVal"), m.slice_val as f32);
            gl.uniform_1_i32(self.loc("uStateCount"), states.len().min(48) as i32);
            let mut a = [0f32; 48 * 4];
            let mut b = [0f32; 48 * 4];
            for (i, s) in states.iter().take(48).enumerate() {
                a[i * 4] = s.n;
                a[i * 4 + 1] = s.l;
                a[i * 4 + 2] = s.m;
                a[i * 4 + 3] = s.f1;
                b[i * 4] = s.f2;
                b[i * 4 + 1] = s.f3;
                b[i * 4 + 2] = s.f4;
            }
            gl.uniform_4_f32_slice(self.loc("uStateA"), &a);
            gl.uniform_4_f32_slice(self.loc("uStateB"), &b);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }
}

fn compile(gl: &glow::Context, kind: u32, src: &str) -> Option<glow::Shader> {
    unsafe {
        let sh = gl.create_shader(kind).ok()?;
        gl.shader_source(sh, src);
        gl.compile_shader(sh);
        if !gl.get_shader_compile_status(sh) {
            log::error!("shader compile error: {}", gl.get_shader_info_log(sh));
            return None;
        }
        Some(sh)
    }
}

pub type Gl = Arc<glow::Context>;
