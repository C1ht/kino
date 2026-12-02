//! Offscreen GL targets for the video: mpv renders into `main`, and a cheap
//! dual-Kawase blur produces `blurred`, which glass panels in the player sample
//! from (backdrop-filter: blur(24..30px) in the design).
//!
//! GL texture names are created once and resized in place, so the egui texture
//! ids registered for them stay valid for the life of the app.

use eframe::egui;
use glow::HasContext;
use std::sync::Arc;

const VS: &str = r#"
out vec2 v_uv;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    v_uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

// Dual-Kawase downsample.
const FS_DOWN: &str = r#"
in vec2 v_uv;
out vec4 o;
uniform sampler2D u_tex;
uniform vec2 u_half;
void main() {
    vec4 s = texture(u_tex, v_uv) * 4.0;
    s += texture(u_tex, v_uv - u_half);
    s += texture(u_tex, v_uv + u_half);
    s += texture(u_tex, v_uv + vec2(u_half.x, -u_half.y));
    s += texture(u_tex, v_uv - vec2(u_half.x, -u_half.y));
    o = s / 8.0;
}
"#;

// Dual-Kawase upsample, plus the design's saturate(1.5).
const FS_UP: &str = r#"
in vec2 v_uv;
out vec4 o;
uniform sampler2D u_tex;
uniform vec2 u_half;
uniform float u_sat;
void main() {
    vec4 s = texture(u_tex, v_uv + vec2(-u_half.x * 2.0, 0.0));
    s += texture(u_tex, v_uv + vec2(-u_half.x, u_half.y)) * 2.0;
    s += texture(u_tex, v_uv + vec2(0.0, u_half.y * 2.0));
    s += texture(u_tex, v_uv + vec2(u_half.x, u_half.y)) * 2.0;
    s += texture(u_tex, v_uv + vec2(u_half.x * 2.0, 0.0));
    s += texture(u_tex, v_uv + vec2(u_half.x, -u_half.y)) * 2.0;
    s += texture(u_tex, v_uv + vec2(0.0, -u_half.y * 2.0));
    s += texture(u_tex, v_uv + vec2(-u_half.x, -u_half.y)) * 2.0;
    vec3 c = s.rgb / 12.0;
    float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
    o = vec4(mix(vec3(l), c, u_sat), 1.0);
}
"#;

struct Target {
    tex: glow::Texture,
    fbo: glow::Framebuffer,
    w: i32,
    h: i32,
}

impl Target {
    unsafe fn new(gl: &glow::Context) -> Self {
        unsafe {
            let tex = gl.create_texture().unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            for (p, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, p, v as i32);
            }
            let fbo = gl.create_framebuffer().unwrap();
            let mut t = Target { tex, fbo, w: 0, h: 0 };
            t.resize(gl, 16, 16);
            t
        }
    }

    unsafe fn resize(&mut self, gl: &glow::Context, w: i32, h: i32) {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) == (self.w, self.h) {
            return;
        }
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                w,
                h,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.tex), 0);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        self.w = w;
        self.h = h;
    }
}

pub struct VideoSurface {
    gl: Arc<glow::Context>,
    main: Target,
    chain: Vec<Target>,
    out: Target,
    down: glow::Program,
    up: glow::Program,
    vao: glow::VertexArray,
    pub main_id: egui::TextureId,
    pub blur_id: egui::TextureId,
}

unsafe fn program(gl: &glow::Context, fs: &str) -> glow::Program {
    unsafe {
        let header = if gl.version().is_embedded { "#version 300 es\nprecision mediump float;\n" } else { "#version 330 core\n" };
        let p = gl.create_program().unwrap();
        let mut shaders = vec![];
        for (kind, src) in [(glow::VERTEX_SHADER, VS), (glow::FRAGMENT_SHADER, fs)] {
            let s = gl.create_shader(kind).unwrap();
            gl.shader_source(s, &format!("{header}{src}"));
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                panic!("shader: {}", gl.get_shader_info_log(s));
            }
            gl.attach_shader(p, s);
            shaders.push(s);
        }
        gl.link_program(p);
        if !gl.get_program_link_status(p) {
            panic!("link: {}", gl.get_program_info_log(p));
        }
        for s in shaders {
            gl.detach_shader(p, s);
            gl.delete_shader(s);
        }
        p
    }
}

impl VideoSurface {
    pub fn new(gl: Arc<glow::Context>, frame: &mut eframe::Frame) -> Self {
        unsafe {
            let main = Target::new(&gl);
            let chain = (0..3).map(|_| Target::new(&gl)).collect();
            let out = Target::new(&gl);
            let down = program(&gl, FS_DOWN);
            let up = program(&gl, FS_UP);
            let vao = gl.create_vertex_array().unwrap();
            let main_id = frame.register_native_glow_texture(main.tex);
            let blur_id = frame.register_native_glow_texture(out.tex);
            VideoSurface { gl, main, chain, out, down, up, vao, main_id, blur_id }
        }
    }

    pub fn size(&self) -> (i32, i32) {
        (self.main.w, self.main.h)
    }

    /// Resize to the window's pixel size. Returns the FBO for mpv to render into.
    pub fn prepare(&mut self, w: i32, h: i32) -> u32 {
        unsafe {
            self.main.resize(&self.gl, w, h);
            let mut cw = w;
            let mut ch = h;
            for t in &mut self.chain {
                cw = (cw / 2).max(1);
                ch = (ch / 2).max(1);
                t.resize(&self.gl, cw, ch);
            }
            self.out.resize(&self.gl, (w / 4).max(1), (h / 4).max(1));
        }
        self.main.fbo.0.get()
    }

    /// Rebuild the blurred copy of `main`. Call after mpv rendered a new frame,
    /// and only when something on screen actually needs the glass effect.
    pub fn blur(&self) {
        let gl = &self.gl;
        unsafe {
            gl.disable(glow::BLEND);
            gl.disable(glow::SCISSOR_TEST);
            gl.bind_vertex_array(Some(self.vao));
            gl.active_texture(glow::TEXTURE0);

            gl.use_program(Some(self.down));
            let uh = gl.get_uniform_location(self.down, "u_half");
            let ut = gl.get_uniform_location(self.down, "u_tex");
            gl.uniform_1_i32(ut.as_ref(), 0);
            let mut src = &self.main;
            for dst in &self.chain {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(dst.fbo));
                gl.viewport(0, 0, dst.w, dst.h);
                gl.bind_texture(glow::TEXTURE_2D, Some(src.tex));
                gl.uniform_2_f32(uh.as_ref(), 0.5 / src.w as f32 * 2.0, 0.5 / src.h as f32 * 2.0);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                src = dst;
            }

            gl.use_program(Some(self.up));
            let uh = gl.get_uniform_location(self.up, "u_half");
            let ut = gl.get_uniform_location(self.up, "u_tex");
            let us = gl.get_uniform_location(self.up, "u_sat");
            gl.uniform_1_i32(ut.as_ref(), 0);
            gl.uniform_1_f32(us.as_ref(), 1.5);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.out.fbo));
            gl.viewport(0, 0, self.out.w, self.out.h);
            gl.bind_texture(glow::TEXTURE_2D, Some(src.tex));
            gl.uniform_2_f32(uh.as_ref(), 0.5 / src.w as f32 * 2.0, 0.5 / src.h as f32 * 2.0);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_vertex_array(None);
            gl.use_program(None);
        }
    }

    pub fn clear(&self) {
        unsafe {
            for t in [&self.main, &self.out] {
                self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(t.fbo));
                self.gl.clear_color(0.0, 0.0, 0.0, 1.0);
                self.gl.clear(glow::COLOR_BUFFER_BIT);
            }
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
    }
}
