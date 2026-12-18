//! Native equivalent of the supplied beUI circle-blur view transition.
use eframe::{
    egui::*,
    egui_glow::CallbackFn,
    glow::{self, HasContext},
};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Reveal {
    start: Option<f64>,
    gpu: Arc<Mutex<Option<Pass>>>,
}

impl Reveal {
    pub fn paint(&mut self, ctx: &Context, changed: bool, motion: bool) {
        let now = ctx.input(|i| i.time);
        let capture = changed && motion;
        if capture {
            self.start = Some(now);
        }
        let Some(start) = self.start else { return };
        let t = if motion {
            ((now - start) / 0.700) as f32
        } else {
            1.
        };
        #[cfg(feature = "qa")]
        let t = if crate::qa::scene().is_some_and(|s| s.contains("reveal")) {
            0.315
        } else {
            t
        };
        if t >= 1. {
            self.start = None;
        } else {
            ctx.request_repaint();
        }
        let gpu = self.gpu.clone();
        // Capture the old panels below the dropdown so its menu isn't frozen.
        let layer = LayerId::new(Order::Middle, Id::new("theme-reveal"));
        ctx.layer_painter(layer).add(PaintCallback {
            rect: ctx.screen_rect(),
            callback: Arc::new(CallbackFn::new(move |info, painter| {
                let gl = painter.gl();
                let mut state = gpu.lock().unwrap();
                let size = info.screen_size_px;
                if (capture || t >= 1. || state.as_ref().is_some_and(|p| p.size != size))
                    && let Some(pass) = state.take()
                {
                    pass.destroy(gl);
                }
                if capture {
                    *state = Pass::capture(gl, size);
                } else if let Some(pass) = state.as_ref() {
                    pass.draw(gl, ease(t), info.pixels_per_point);
                }
            })),
        });
    }
}

// CSS cubic-bezier(.4, 0, .2, 1) maps elapsed x to progress y.
fn ease(x: f32) -> f32 {
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..18 {
        let u = (lo + hi) * 0.5;
        if u * (1.2 + u * (-1.8 + 1.6 * u)) < x {
            lo = u
        } else {
            hi = u
        }
    }
    hi * hi * (3. - 2. * hi)
}

struct Pass {
    program: glow::Program,
    old: glow::Texture,
    scratch: glow::Texture,
    size: [u32; 2],
}

impl Pass {
    // The callback runs with the window's GL context and egui VAO bound.
    // Resources live only for the reveal, or until the window context closes.
    fn capture(gl: &glow::Context, size: [u32; 2]) -> Option<Self> {
        unsafe {
            let program = gl.create_program().ok()?;
            for (kind, source) in [
                (
                    glow::VERTEX_SHADER,
                    "#version 330 core
                void main() {
                    vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
                    gl_Position = vec4(p*2.0-1.0,0,1);
                }",
                ),
                (glow::FRAGMENT_SHADER, include_str!("reveal.frag")),
            ] {
                let Ok(shader) = gl.create_shader(kind) else {
                    gl.delete_program(program);
                    return None;
                };
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                gl.attach_shader(program, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                eprintln!(
                    "Theme reveal unavailable: {}",
                    gl.get_program_info_log(program)
                );
                gl.delete_program(program);
                return None;
            }
            let Ok(old) = gl.create_texture() else {
                gl.delete_program(program);
                return None;
            };
            let Ok(scratch) = gl.create_texture() else {
                gl.delete_texture(old);
                gl.delete_program(program);
                return None;
            };
            gl.active_texture(glow::TEXTURE0);
            for tex in [old, scratch] {
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                for param in [glow::TEXTURE_WRAP_S, glow::TEXTURE_WRAP_T] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, param, glow::CLAMP_TO_EDGE as i32);
                }
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MIN_FILTER,
                    glow::LINEAR as i32,
                );
                gl.copy_tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8,
                    0,
                    0,
                    size[0] as i32,
                    size[1] as i32,
                    0,
                );
            }
            Some(Self {
                program,
                old,
                scratch,
                size,
            })
        }
    }

    fn draw(&self, gl: &glow::Context, progress: f32, scale: f32) {
        // Reuse the back buffer for the horizontal pass. The vertical pass
        // composites the blurred new view over the stationary old snapshot.
        unsafe {
            gl.disable(glow::BLEND);
            gl.use_program(Some(self.program));
            let loc = |name| gl.get_uniform_location(self.program, name);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.old));
            gl.uniform_1_i32(loc("previous").as_ref(), 1);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scratch));
            gl.uniform_1_f32(loc("progress").as_ref(), progress);
            gl.uniform_1_f32(loc("sigma").as_ref(), 8. * scale * (1. - progress));
            for vertical in [0, 1] {
                gl.copy_tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    0,
                    0,
                    self.size[0] as i32,
                    self.size[1] as i32,
                );
                gl.uniform_1_i32(loc("vertical").as_ref(), vertical);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            }
        }
    }

    fn destroy(self, gl: &glow::Context) {
        unsafe {
            gl.delete_texture(self.old);
            gl.delete_texture(self.scratch);
            gl.delete_program(self.program);
        }
    }
}

#[test]
fn material_curve() {
    assert!(ease(0.) < 0.0001);
    assert!((ease(0.5) - 0.77556).abs() < 0.0001);
    assert_eq!(ease(1.), 1.);
}
