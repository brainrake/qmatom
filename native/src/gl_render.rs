//! Offscreen GL ES 3.0 renderer using the exact shaders shared with the web
//! build (../shaders/*). gpui only accepts CPU-side `RenderImage`s, so each
//! frame is read back with glReadPixels and handed to the UI.

use glow::HasContext;
use khronos_egl as egl;
use qmatom_core::model::{Model, SLICE_NONE};

pub const VIEW_DIST: f64 = 12.0;
pub const ZOOM: f64 = 16.55;
pub const ZOOM_SLICED: f64 = 8.0;

const RAY_VERT: &str = include_str!("../../shaders/ray.vert");
const RAY_FRAG: &str = include_str!("../../shaders/ray.frag");

pub struct GlRenderer {
    _instance: egl::DynamicInstance<egl::EGL1_5>,
    _display: egl::Display,
    _context: egl::Context,
    gl: glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    locs: Vec<(&'static str, Option<glow::UniformLocation>)>,
    size: (i32, i32),
}

impl GlRenderer {
    pub fn new() -> Option<Self> {
        // EGL_PLATFORM_SURFACELESS_MESA
        const PLATFORM_SURFACELESS_MESA: egl::Enum = 0x31DD;
        // libEGL.so.1 (libglvnd) on most distros; NixOS ships Mesa's
        // implementation directly as libEGL_mesa.so.
        let lib = ["libEGL.so.1", "libEGL_mesa.so", "libEGL.so"]
            .iter()
            .find_map(|name| unsafe { libloading::Library::new(name) }.ok())
            .or_else(|| {
                log::warn!("egl: no libEGL found");
                None
            })?;
        let instance = unsafe { egl::DynamicInstance::<egl::EGL1_5>::load_required_from(lib) }
            .map_err(|e| log::warn!("egl: load_required_from: {e:?}"))
            .ok()?;
        // Prefer the surfaceless platform; fall back to the X11 default display
        // (the same X server gpui already runs on).
        let display = unsafe {
            instance
                .get_platform_display(
                    PLATFORM_SURFACELESS_MESA,
                    egl::DEFAULT_DISPLAY,
                    &[egl::ATTRIB_NONE],
                )
                .ok()
                .or_else(|| instance.get_display(egl::DEFAULT_DISPLAY))
        }
        .ok_or_else(|| log::warn!("egl: no display (surfaceless and x11 both failed)"))
        .ok()?;
        instance
            .initialize(display)
            .map_err(|e| log::warn!("egl: initialize: {e:?}"))
            .ok()?;
        instance
            .bind_api(egl::OPENGL_ES_API)
            .map_err(|e| log::warn!("egl: bind_client_api: {e:?}"))
            .ok()?;
        let config = match instance.choose_first_config(
            display,
            &[
                egl::SURFACE_TYPE,
                egl::PBUFFER_BIT,
                egl::RENDERABLE_TYPE,
                egl::OPENGL_ES3_BIT,
                egl::NONE,
            ],
        ) {
            Ok(Some(c)) => c,
            Ok(None) => {
                log::warn!("egl: no GLES3 config");
                return None;
            }
            Err(e) => {
                log::warn!("egl: choose_first_config: {e:?}");
                return None;
            }
        };
        let context = instance
            .create_context(
                display,
                config,
                None,
                &[egl::CONTEXT_MAJOR_VERSION, 3, egl::CONTEXT_MINOR_VERSION, 0, egl::NONE],
            )
            .map_err(|e| log::warn!("egl: create_context: {e:?}"))
            .ok()?;
        instance
            .make_current(display, None, None, Some(context))
            .map_err(|e| log::warn!("egl: make_current: {e:?}"))
            .ok()?;

        let gl = unsafe {
            glow::Context::from_loader_function(|s: &str| {
                instance
                    .get_proc_address(s)
                    .map(|f| f as *const _)
                    .unwrap_or(std::ptr::null())
            })
        };

        let program = unsafe {
            let vs = compile(&gl, glow::VERTEX_SHADER, RAY_VERT)?;
            let fs = compile(&gl, glow::FRAGMENT_SHADER, RAY_FRAG)?;
            let p = gl.create_program().ok()?;
            gl.attach_shader(p, vs);
            gl.attach_shader(p, fs);
            gl.link_program(p);
            if !gl.get_program_link_status(p) {
                log::error!("link error: {}", gl.get_program_info_log(p));
                return None;
            }
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            p
        };

        let vao = unsafe { gl.create_vertex_array().ok()? };
        let fbo = unsafe { gl.create_framebuffer().ok()? };
        let tex = unsafe { gl.create_texture().ok()? };

        let names = [
            "uRes", "uCam", "uDirX", "uDirY", "uDirZ", "uRadius", "uRhoScale", "uArayX",
            "uArayY", "uColorMult", "uSamples", "uColor", "uSliced", "uSliceAxis",
            "uSliceVal", "uStateCount", "uStateA", "uStateB",
        ];
        let locs = names
            .iter()
            .map(|n| (*n, unsafe { gl.get_uniform_location(program, n) }))
            .collect();

        unsafe {
            // fullscreen triangle
            gl.bind_vertex_array(Some(vao));
            let vbo = gl.create_buffer().ok()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let verts: [f32; 6] = [-1.0, -1.0, 3.0, -1.0, -1.0, 3.0];
            let bytes = std::slice::from_raw_parts(
                verts.as_ptr() as *const u8,
                std::mem::size_of_val(&verts),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
        }

        Some(GlRenderer {
            _instance: instance,
            _display: display,
            _context: context,
            gl,
            program,
            vao,
            fbo,
            tex,
            locs,
            size: (0, 0),
        })
    }

    fn loc(&self, name: &str) -> Option<&glow::UniformLocation> {
        self.locs.iter().find(|(n, _)| *n == name).and_then(|(_, l)| l.as_ref())
    }

    fn ensure_size(&mut self, w: i32, h: i32) {
        if self.size == (w, h) {
            return;
        }
        self.size = (w, h);
        let gl = &self.gl;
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
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(self.tex),
                0,
            );
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                log::error!("fbo incomplete: {status:#x}");
            }
        }
    }

    /// Renders one frame; returns BGRA rows top-down (gpui's RenderImage layout).
    pub fn render(&mut self, m: &Model, rot: &[f64; 9], w: i32, h: i32) -> Vec<u8> {
        self.ensure_size(w, h);
        let gl = &self.gl;
        let zoom = if m.slice_sel != SLICE_NONE { ZOOM_SLICED } else { ZOOM };
        let izoom = 1.0 / zoom;
        let bound_view = m.bound_radius() * 2.0 / m.scale_bar as f64;
        let states = m.shader_states();

        let cam = [
            (VIEW_DIST * rot[2]) as f32,
            (VIEW_DIST * rot[5]) as f32,
            (VIEW_DIST * rot[8]) as f32,
        ];
        // same row/column convention as the web renderer
        let dir_x = [rot[0] as f32, rot[3] as f32, rot[6] as f32];
        let dir_y = [rot[1] as f32, rot[4] as f32, rot[7] as f32];
        let dir_z = [rot[2] as f32, rot[5] as f32, rot[8] as f32];

        unsafe {
            gl.viewport(0, 0, w, h);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);

            gl.uniform_2_f32(self.loc("uRes"), w as f32, h as f32);
            gl.uniform_3_f32(self.loc("uCam"), cam[0], cam[1], cam[2]);
            gl.uniform_3_f32(self.loc("uDirX"), dir_x[0], dir_x[1], dir_x[2]);
            gl.uniform_3_f32(self.loc("uDirY"), dir_y[0], dir_y[1], dir_y[2]);
            gl.uniform_3_f32(self.loc("uDirZ"), dir_z[0], dir_z[1], dir_z[2]);
            gl.uniform_1_f32(self.loc("uRadius"), bound_view as f32);
            gl.uniform_1_f32(self.loc("uRhoScale"), m.scale_bar as f32 / 2.0);
            gl.uniform_1_f32(self.loc("uArayX"), izoom as f32);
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

            let mut rgba = vec![0u8; (w * h * 4) as usize];
            gl.read_pixels(
                0,
                0,
                w,
                h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut rgba)),
            );

            // GL rows are bottom-up and RGBA; gpui wants top-down BGRA.
            let mut out = vec![0u8; rgba.len()];
            let stride = (w * 4) as usize;
            for y in 0..h as usize {
                let src = &rgba[(y * stride)..][..stride];
                let dst_row = (h as usize - 1 - y) * stride;
                let dst = &mut out[dst_row..][..stride];
                for x in 0..w as usize {
                    dst[x * 4] = src[x * 4 + 2];
                    dst[x * 4 + 1] = src[x * 4 + 1];
                    dst[x * 4 + 2] = src[x * 4];
                    dst[x * 4 + 3] = 255;
                }
            }
            out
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

