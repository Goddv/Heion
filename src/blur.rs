//! A Gaussian blur of part of the framebuffer, done on the GPU from start to
//! finish.
//!
//! The chrome frosts itself against a blurred copy of the page, and a page
//! transition carries a copy of the page it is leaving. Both used to be made
//! the same way: shrink the page with a blit, read the pixels back, blur them
//! on the CPU, and upload the result as a texture. The readback was the
//! expensive part. `glReadPixels` into client memory makes the CPU wait for
//! the GPU to finish everything queued before it, so each copy was a stall,
//! and the frost was refreshed only eight times a second to keep that bearable.
//!
//! Here the copy never leaves the GPU. The page is shrunk in two blits, so it
//! is filtered rather than decimated, then blurred in two separable passes
//! into a texture that egui draws straight from. The last pass also turns the
//! picture the right way up and composites it over the chrome's colour, which
//! the CPU used to do byte by byte. It is cheap enough to run every frame, so
//! the frost now follows the page as it scrolls.
//!
//! One thing still has to reach the CPU: how light the frost is, which decides
//! whether text over it is drawn light or dark. The blurred copy is shrunk
//! once more, to a few thousand pixels, and read through a pixel buffer and a
//! fence, so the CPU picks it up a frame or two later without ever waiting.

use std::time::{Duration, Instant};

use glow::HasContext as _;

use crate::theme::LUMA_CELLS;

/// How often the lightness map is refreshed. It decides the colour of text,
/// which must not flicker as the page scrolls under it, and a page's overall
/// lightness changes slowly.
const LUMA_EVERY: Duration = Duration::from_millis(120);

/// The long side of the copy the lightness map is measured from. The copy is
/// already blurred, so shrinking it this far loses nothing the eight-by-eight
/// map could show.
const LUMA_SIDE: i32 = 64;

/// The most taps the shader takes on either side of a pixel. Three standard
/// deviations cover all but a fraction of a percent of a Gaussian, and the
/// largest blur asked for is about nine pixels.
const MAX_RADIUS: i32 = 48;

/// A texture with a framebuffer that draws into it.
#[derive(Clone, Copy)]
struct Target {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
}

/// A lightness readback in flight.
struct Pending {
    buffer: glow::Buffer,
    fence: glow::Fence,
    size: (i32, i32),
}

// SAFETY: a fence is a raw pointer, so it is not `Send` by default. egui needs
// a paint callback, and so everything it captures, to be `Send + Sync`, but it
// runs every callback on the thread that owns the GL context, which is the
// only thread that ever creates, waits on or deletes this fence.
unsafe impl Send for Pending {}

/// The GL objects behind one blurred copy, made once and reused.
pub struct GpuBlur {
    program: glow::Program,
    /// Bound for the draw, which needs one in a core profile even though the
    /// triangle's corners come from `gl_VertexID` rather than from a buffer.
    array: glow::VertexArray,
    uniforms: Uniforms,
    /// The page at twice the copy's size, then at its size, then blurred one
    /// way, then the other into `output`.
    wide: Target,
    small: Target,
    scratch: Target,
    output: Target,
    /// `output` shrunk for the lightness map to be read from.
    measure: Target,
    measure_size: (i32, i32),
    size: (i32, i32),
    wide_size: (i32, i32),
    /// Whether the lightness map is wanted at all. The transition's copy does
    /// not need one.
    wants_luma: bool,
    pending: Option<Pending>,
    luma: Option<[u8; LUMA_CELLS * LUMA_CELLS]>,
    luma_asked: Option<Instant>,
}

struct Uniforms {
    source: Option<glow::UniformLocation>,
    step: Option<glow::UniformLocation>,
    sigma: Option<glow::UniformLocation>,
    radius: Option<glow::UniformLocation>,
    finish: Option<glow::UniformLocation>,
    ground: Option<glow::UniformLocation>,
}

/// The GL state a blur changes, saved so it can be put back. egui puts back
/// most of its own after a paint callback, but not the framebuffer bindings,
/// and the transition's copy is taken outside egui altogether.
struct Saved {
    draw: i32,
    read: i32,
    program: i32,
    array: i32,
    texture: i32,
    active: i32,
    pack: i32,
    viewport: [i32; 4],
    blend: bool,
    scissor: bool,
}

impl Saved {
    /// # Safety
    ///
    /// A GL context must be current.
    unsafe fn take(gl: &glow::Context) -> Saved {
        // SAFETY: a current context, which the caller promises.
        unsafe {
            let mut viewport = [0; 4];
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            Saved {
                draw: gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING),
                read: gl.get_parameter_i32(glow::READ_FRAMEBUFFER_BINDING),
                program: gl.get_parameter_i32(glow::CURRENT_PROGRAM),
                array: gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING),
                active: gl.get_parameter_i32(glow::ACTIVE_TEXTURE),
                texture: {
                    gl.active_texture(glow::TEXTURE0);
                    gl.get_parameter_i32(glow::TEXTURE_BINDING_2D)
                },
                pack: gl.get_parameter_i32(glow::PIXEL_PACK_BUFFER_BINDING),
                viewport,
                blend: gl.is_enabled(glow::BLEND),
                scissor: gl.is_enabled(glow::SCISSOR_TEST),
            }
        }
    }

    /// # Safety
    ///
    /// The same context [`Saved::take`] was called with must be current.
    unsafe fn restore(&self, gl: &glow::Context) {
        let id = |value: i32| std::num::NonZeroU32::new(value as u32);
        // SAFETY: a current context, and every name restored here was read
        // from it a moment ago.
        unsafe {
            gl.bind_framebuffer(
                glow::DRAW_FRAMEBUFFER,
                id(self.draw).map(glow::NativeFramebuffer),
            );
            gl.bind_framebuffer(
                glow::READ_FRAMEBUFFER,
                id(self.read).map(glow::NativeFramebuffer),
            );
            gl.use_program(id(self.program).map(glow::NativeProgram));
            gl.bind_vertex_array(id(self.array).map(glow::NativeVertexArray));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, id(self.texture).map(glow::NativeTexture));
            gl.active_texture(self.active as u32);
            gl.bind_buffer(
                glow::PIXEL_PACK_BUFFER,
                id(self.pack).map(glow::NativeBuffer),
            );
            let [x, y, width, height] = self.viewport;
            gl.viewport(x, y, width, height);
            if self.blend {
                gl.enable(glow::BLEND);
            } else {
                gl.disable(glow::BLEND);
            }
            if self.scissor {
                gl.enable(glow::SCISSOR_TEST);
            } else {
                gl.disable(glow::SCISSOR_TEST);
            }
        }
    }
}

const VERTEX: &str = "out vec2 uv;\n\
    void main() {\n\
        vec2 corner = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));\n\
        uv = corner;\n\
        gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);\n\
    }\n";

/// One direction of a separable Gaussian. `step` is one texel along the
/// direction being blurred. On the last pass, `finish` turns the picture the
/// right way up — GL's rows run from the bottom, egui's from the top — and
/// composites the premultiplied page over `ground`, so what egui samples is
/// opaque, as the CPU's copy was.
const FRAGMENT: &str = "uniform sampler2D source;\n\
    uniform vec2 step;\n\
    uniform float sigma;\n\
    uniform int radius;\n\
    uniform int finish;\n\
    uniform vec3 ground;\n\
    in vec2 uv;\n\
    out vec4 colour;\n\
    void main() {\n\
        vec2 at = finish == 1 ? vec2(uv.x, 1.0 - uv.y) : uv;\n\
        vec4 sum = texture(source, at);\n\
        float total = 1.0;\n\
        float spread = 2.0 * sigma * sigma;\n\
        for (int i = 1; i <= radius; i++) {\n\
            float weight = exp(-float(i * i) / spread);\n\
            vec2 offset = step * float(i);\n\
            sum += (texture(source, at + offset) + texture(source, at - offset)) * weight;\n\
            total += 2.0 * weight;\n\
        }\n\
        vec4 blurred = sum / total;\n\
        colour = finish == 1 ? vec4(blurred.rgb + ground * (1.0 - blurred.a), 1.0) : blurred;\n\
    }\n";

impl GpuBlur {
    /// Compile the program and make the objects that do not depend on size.
    ///
    /// # Safety
    ///
    /// A GL context must be current on this thread.
    pub unsafe fn new(gl: &glow::Context, wants_luma: bool) -> Option<GpuBlur> {
        // SAFETY: a current context, which the caller promises. Everything
        // made here is either kept or deleted before returning.
        unsafe {
            let header = if gl.version().is_embedded {
                "#version 300 es\nprecision highp float;\nprecision highp int;\n"
            } else {
                "#version 150\n"
            };
            let program = gl.create_program().ok()?;
            let mut shaders = Vec::new();
            for (kind, body) in [
                (glow::VERTEX_SHADER, VERTEX),
                (glow::FRAGMENT_SHADER, FRAGMENT),
            ] {
                let Ok(shader) = gl.create_shader(kind) else {
                    discard(gl, program, &shaders);
                    return None;
                };
                gl.shader_source(shader, &format!("{header}{body}"));
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    log::warn!("blur: {}", gl.get_shader_info_log(shader));
                    gl.delete_shader(shader);
                    discard(gl, program, &shaders);
                    return None;
                }
                gl.attach_shader(program, shader);
                shaders.push(shader);
            }
            gl.link_program(program);
            for shader in shaders {
                gl.detach_shader(program, shader);
                gl.delete_shader(shader);
            }
            if !gl.get_program_link_status(program) {
                log::warn!("blur: {}", gl.get_program_info_log(program));
                gl.delete_program(program);
                return None;
            }
            let uniforms = Uniforms {
                source: gl.get_uniform_location(program, "source"),
                step: gl.get_uniform_location(program, "step"),
                sigma: gl.get_uniform_location(program, "sigma"),
                radius: gl.get_uniform_location(program, "radius"),
                finish: gl.get_uniform_location(program, "finish"),
                ground: gl.get_uniform_location(program, "ground"),
            };
            let made = (|| {
                Some((
                    gl.create_vertex_array().ok()?,
                    target(gl)?,
                    target(gl)?,
                    target(gl)?,
                    target(gl)?,
                    target(gl)?,
                ))
            })();
            let Some((array, wide, small, scratch, output, measure)) = made else {
                gl.delete_program(program);
                return None;
            };
            Some(GpuBlur {
                program,
                array,
                uniforms,
                wide,
                small,
                scratch,
                output,
                measure,
                measure_size: (0, 0),
                size: (0, 0),
                wide_size: (0, 0),
                wants_luma,
                pending: None,
                luma: None,
                luma_asked: None,
            })
        }
    }

    /// The texture the finished copy is in. Its name never changes, so egui
    /// needs to be told about it once; its contents change with every
    /// [`GpuBlur::run`].
    pub fn texture(&self) -> glow::Texture {
        self.output.texture
    }

    /// Copy `source` — a rectangle of the framebuffer bound for drawing, in
    /// physical pixels with a bottom-left origin — into the output texture at
    /// `size`, blurred by `sigma` texels and composited over `ground`.
    ///
    /// Returns whether it worked. It does not when the page's framebuffer is
    /// multisampled or of a format a blit cannot scale out of.
    ///
    /// # Safety
    ///
    /// The context these objects were made on must be current.
    pub unsafe fn run(
        &mut self,
        gl: &glow::Context,
        source: [i32; 4],
        size: (i32, i32),
        sigma: f32,
        ground: egui::Color32,
    ) -> bool {
        let [x, y, width, height] = source;
        // A blit that shrinks by more than two to one samples only some of
        // the pixels it covers, and text shimmers in the frost as the page
        // scrolls. Shrinking to twice the size first, and then to the size,
        // keeps every blit at two to one or less for any page that is less
        // than four times the copy's size, which a window always is.
        let wide_size = (
            (size.0 * 2).min(width).max(size.0),
            (size.1 * 2).min(height).max(size.1),
        );
        // SAFETY: the caller promises the context, and `saved` puts back what
        // this changes before returning.
        unsafe {
            let saved = Saved::take(gl);
            if self.size != size {
                resize(gl, self.small, size);
                resize(gl, self.scratch, size);
                resize(gl, self.output, size);
                self.size = size;
            }
            if self.wide_size != wide_size {
                resize(gl, self.wide, wide_size);
                self.wide_size = wide_size;
            }

            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            while gl.get_error() != glow::NO_ERROR {}
            gl.bind_framebuffer(
                glow::READ_FRAMEBUFFER,
                std::num::NonZeroU32::new(saved.draw as u32).map(glow::NativeFramebuffer),
            );
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.wide.framebuffer));
            gl.blit_framebuffer(
                x,
                y,
                x + width,
                y + height,
                0,
                0,
                wide_size.0,
                wide_size.1,
                glow::COLOR_BUFFER_BIT,
                glow::LINEAR,
            );
            let error = gl.get_error();
            if error != glow::NO_ERROR {
                log::warn!("blur: the page copy failed (GL error {error:#x})");
                saved.restore(gl);
                return false;
            }
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.wide.framebuffer));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.small.framebuffer));
            gl.blit_framebuffer(
                0,
                0,
                wide_size.0,
                wide_size.1,
                0,
                0,
                size.0,
                size.1,
                glow::COLOR_BUFFER_BIT,
                glow::LINEAR,
            );

            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.array));
            gl.active_texture(glow::TEXTURE0);
            gl.uniform_1_i32(self.uniforms.source.as_ref(), 0);
            gl.uniform_1_f32(self.uniforms.sigma.as_ref(), sigma.max(0.0));
            let radius = if sigma > 0.0 {
                ((sigma * 3.0).ceil() as i32).clamp(1, MAX_RADIUS)
            } else {
                0
            };
            gl.uniform_1_i32(self.uniforms.radius.as_ref(), radius);
            gl.uniform_3_f32(
                self.uniforms.ground.as_ref(),
                f32::from(ground.r()) / 255.0,
                f32::from(ground.g()) / 255.0,
                f32::from(ground.b()) / 255.0,
            );
            gl.viewport(0, 0, size.0, size.1);
            let passes = [
                (self.small, self.scratch, (1.0 / size.0 as f32, 0.0), 0),
                (self.scratch, self.output, (0.0, 1.0 / size.1 as f32), 1),
            ];
            for (from, to, (step_x, step_y), finish) in passes {
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(to.framebuffer));
                gl.bind_texture(glow::TEXTURE_2D, Some(from.texture));
                gl.uniform_2_f32(self.uniforms.step.as_ref(), step_x, step_y);
                gl.uniform_1_i32(self.uniforms.finish.as_ref(), finish);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            }

            if self.wants_luma
                && self.pending.is_none()
                && self
                    .luma_asked
                    .is_none_or(|asked| asked.elapsed() >= LUMA_EVERY)
            {
                self.ask_for_luma(gl);
            }
            saved.restore(gl);
            true
        }
    }

    /// Start reading back a shrunk copy of the output for the lightness map,
    /// without waiting for it.
    ///
    /// Not a mip level of the output, which would be the obvious source: on
    /// the Mac's GL, mipmaps generated from a texture that has just been drawn
    /// into came back holding the chrome's colour and none of the page.
    ///
    /// # Safety
    ///
    /// The context these objects were made on must be current. Leaves the
    /// framebuffer and pixel-pack buffer bindings changed.
    unsafe fn ask_for_luma(&mut self, gl: &glow::Context) {
        let scale = (LUMA_SIDE as f32 / self.size.0.max(self.size.1) as f32).min(1.0);
        let size = (
            ((self.size.0 as f32 * scale) as i32).max(1),
            ((self.size.1 as f32 * scale) as i32).max(1),
        );
        let bytes = size.0 * size.1 * 4;
        // SAFETY: a current context. The read is into a pixel-pack buffer of
        // exactly the size the read writes, with the pack state stated rather
        // than assumed, so the driver writes nowhere else.
        unsafe {
            if self.measure_size != size {
                resize(gl, self.measure, size);
                self.measure_size = size;
            }
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.output.framebuffer));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.measure.framebuffer));
            gl.blit_framebuffer(
                0,
                0,
                self.size.0,
                self.size.1,
                0,
                0,
                size.0,
                size.1,
                glow::COLOR_BUFFER_BIT,
                glow::LINEAR,
            );
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.measure.framebuffer));
            let Ok(buffer) = gl.create_buffer() else {
                return;
            };
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(buffer));
            gl.buffer_data_size(glow::PIXEL_PACK_BUFFER, bytes, glow::STREAM_READ);
            let previous_alignment = gl.get_parameter_i32(glow::PACK_ALIGNMENT);
            let previous_row_length = gl.get_parameter_i32(glow::PACK_ROW_LENGTH);
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
            gl.pixel_store_i32(glow::PACK_ROW_LENGTH, 0);
            gl.read_pixels(
                0,
                0,
                size.0,
                size.1,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::BufferOffset(0),
            );
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, previous_alignment);
            gl.pixel_store_i32(glow::PACK_ROW_LENGTH, previous_row_length);
            match gl.fence_sync(glow::SYNC_GPU_COMMANDS_COMPLETE, 0) {
                Ok(fence) => {
                    self.pending = Some(Pending {
                        buffer,
                        fence,
                        size,
                    });
                    self.luma_asked = Some(Instant::now());
                },
                Err(_) => gl.delete_buffer(buffer),
            }
        }
    }

    /// The latest lightness map, collecting a readback that has finished.
    /// Never waits for one that has not.
    ///
    /// # Safety
    ///
    /// The context these objects were made on must be current.
    pub unsafe fn luma(&mut self, gl: &glow::Context) -> Option<[u8; LUMA_CELLS * LUMA_CELLS]> {
        // SAFETY: a current context. The mapping is read within its length
        // and unmapped before the buffer is deleted.
        unsafe {
            if let Some(pending) = &self.pending {
                let status = gl.client_wait_sync(pending.fence, 0, 0);
                if status == glow::ALREADY_SIGNALED || status == glow::CONDITION_SATISFIED {
                    let pending = self.pending.take().expect("checked above");
                    let (width, height) = (pending.size.0 as usize, pending.size.1 as usize);
                    let length = width * height * 4;
                    let previous = gl.get_parameter_i32(glow::PIXEL_PACK_BUFFER_BINDING);
                    gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(pending.buffer));
                    let mapped = gl.map_buffer_range(
                        glow::PIXEL_PACK_BUFFER,
                        0,
                        length as i32,
                        glow::MAP_READ_BIT,
                    );
                    if !mapped.is_null() {
                        let bytes = std::slice::from_raw_parts(mapped, length);
                        let image =
                            egui::ColorImage::from_rgba_premultiplied([width, height], bytes);
                        self.luma = Some(crate::theme::luma_map(&image));
                        gl.unmap_buffer(glow::PIXEL_PACK_BUFFER);
                    }
                    gl.bind_buffer(
                        glow::PIXEL_PACK_BUFFER,
                        std::num::NonZeroU32::new(previous as u32).map(glow::NativeBuffer),
                    );
                    gl.delete_sync(pending.fence);
                    gl.delete_buffer(pending.buffer);
                }
            }
        }
        self.luma
    }

    /// Forget the lightness map, because the page it was taken of has gone.
    ///
    /// # Safety
    ///
    /// The context these objects were made on must be current.
    pub unsafe fn forget(&mut self, gl: &glow::Context) {
        // SAFETY: a current context; the fence and buffer are deleted once.
        unsafe {
            if let Some(pending) = self.pending.take() {
                gl.delete_sync(pending.fence);
                gl.delete_buffer(pending.buffer);
            }
        }
        self.luma = None;
        self.luma_asked = None;
    }
}

/// A texture and a framebuffer drawing into it, at no size yet.
///
/// # Safety
///
/// A GL context must be current.
unsafe fn target(gl: &glow::Context) -> Option<Target> {
    // SAFETY: a current context; the texture binding is put back.
    unsafe {
        let texture = gl.create_texture().ok()?;
        let previous = gl.get_parameter_i32(glow::TEXTURE_BINDING_2D);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            // The blur reaches past the edge, and what it finds there must be
            // the page's own edge carried outward, not the opposite side.
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
        }
        gl.bind_texture(
            glow::TEXTURE_2D,
            std::num::NonZeroU32::new(previous as u32).map(glow::NativeTexture),
        );
        let Ok(framebuffer) = gl.create_framebuffer() else {
            gl.delete_texture(texture);
            return None;
        };
        Some(Target {
            framebuffer,
            texture,
        })
    }
}

/// Give `target` storage of `size`, cleared, keeping its texture's name.
///
/// # Safety
///
/// A GL context must be current. Leaves the draw framebuffer and texture
/// bindings changed.
unsafe fn resize(gl: &glow::Context, target: Target, size: (i32, i32)) {
    // SAFETY: a current context. Allocated with pixels rather than left
    // undefined, so a failed blit can never show another texture's memory.
    unsafe {
        let blank = vec![0_u8; (size.0 as usize) * (size.1 as usize) * 4];
        gl.bind_texture(glow::TEXTURE_2D, Some(target.texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            size.0,
            size.1,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&blank)),
        );
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(target.framebuffer));
        gl.framebuffer_texture_2d(
            glow::DRAW_FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(target.texture),
            0,
        );
    }
}

/// # Safety
///
/// A GL context must be current, and the objects must belong to it.
unsafe fn discard(gl: &glow::Context, program: glow::Program, shaders: &[glow::Shader]) {
    // SAFETY: as the caller promises; each is deleted once.
    unsafe {
        for shader in shaders {
            gl.detach_shader(program, *shader);
            gl.delete_shader(*shader);
        }
        gl.delete_program(program);
    }
}
