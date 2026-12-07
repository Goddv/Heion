//! The window's shadow on Wayland, drawn the way GNOME's own windows draw it.
//!
//! A Wayland compositor does not decorate a client that asks for no
//! decorations, and Mutter never does: a GTK window's rounded corners, outline
//! and shadow are all drawn by GTK itself. Heion's window has no title bar, so
//! without this it was a square slab with nothing around it among windows that
//! all have a soft shadow.
//!
//! The shadow cannot go in the window's own surface. winit sets the window
//! geometry — the rectangle the compositor snaps, tiles and maximizes — to the
//! whole surface, so a margin for the shadow inside it would be counted as
//! window. Instead it lives in a subsurface placed below the window and
//! reaching past its edges. Whatever a surface tree draws outside its window
//! geometry is what xdg-shell means by a shadow, which is how the compositor
//! sees GTK's too.
//!
//! The values are libadwaita's: `window.csd` and `window.csd:backdrop`, and
//! nothing at all when the window is maximized or fullscreen.

use std::os::fd::{AsFd as _, AsRawFd as _, FromRawFd as _};

use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_region::WlRegion;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_shm::{Format, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::protocol::wl_subcompositor::WlSubcompositor;
use wayland_client::protocol::wl_subsurface::WlSubsurface;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy as _, QueueHandle, delegate_noop};
use winit::raw_window_handle::{
    HasDisplayHandle as _, HasWindowHandle as _, RawDisplayHandle, RawWindowHandle,
};
use winit::window::Window;

/// One `box-shadow` layer, centred: blur radius, spread and opacity.
struct Layer {
    blur: f32,
    spread: f32,
    alpha: f32,
}

/// `window.csd`.
const FOCUSED: [Layer; 3] = [
    Layer {
        blur: 14.0,
        spread: 5.0,
        alpha: 0.15,
    },
    Layer {
        blur: 5.0,
        spread: 2.0,
        alpha: 0.10,
    },
    Layer {
        blur: 0.0,
        spread: 1.0,
        alpha: 0.05,
    },
];
/// `window.csd:backdrop`.
const BACKDROP: [Layer; 2] = [
    Layer {
        blur: 10.0,
        spread: 5.0,
        alpha: 0.08,
    },
    Layer {
        blur: 0.0,
        spread: 1.0,
        alpha: 0.05,
    },
];

/// How far the shadow reaches past the window, in logical pixels: the widest
/// spread plus three standard deviations of the widest blur.
const MARGIN: u32 = 28;

/// What the shadow was last drawn for, so it is only redrawn when that changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Look {
    width: u32,
    height: u32,
    scale: u32,
    focused: bool,
}

pub struct Shadow {
    connection: Connection,
    queue: EventQueue<State>,
    shm: WlShm,
    surface: WlSurface,
    subsurface: WlSubsurface,
    /// The buffer on screen, kept until the next one replaces it.
    buffer: Option<WlBuffer>,
    drawn: Option<Look>,
}

struct State;

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: WlCompositor);
delegate_noop!(State: WlSubcompositor);
delegate_noop!(State: WlSubsurface);
delegate_noop!(State: WlRegion);
delegate_noop!(State: WlShmPool);
delegate_noop!(State: ignore WlShm);
delegate_noop!(State: ignore WlSurface);
delegate_noop!(State: ignore WlBuffer);

impl Shadow {
    /// A shadow under `window`, or `None` when it is not a Wayland window or
    /// the compositor lacks what it takes.
    pub fn new(window: &Window) -> Option<Shadow> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else {
            return None;
        };
        let RawWindowHandle::Wayland(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: winit's display outlives this: `App` drops everything in
        // `exiting`, while the event loop still holds the connection. As a
        // foreign display, this backend never closes it.
        let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
        let connection = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<State>(&connection).ok()?;
        let qh = queue.handle();
        let compositor: WlCompositor = globals.bind(&qh, 1..=4, ()).ok()?;
        let subcompositor: WlSubcompositor = globals.bind(&qh, 1..=1, ()).ok()?;
        let shm: WlShm = globals.bind(&qh, 1..=1, ()).ok()?;
        // SAFETY: winit's `wl_surface`, alive for as long as the window is,
        // which outlives this.
        let id =
            unsafe { ObjectId::from_ptr(WlSurface::interface(), handle.surface.as_ptr().cast()) }
                .ok()?;
        let parent = WlSurface::from_id(&connection, id).ok()?;

        let surface = compositor.create_surface(&qh, ());
        let subsurface = subcompositor.get_subsurface(&surface, &parent, &qh, ());
        subsurface.place_below(&parent);
        // Synchronised, so what is set here lands with the window's next
        // frame rather than ahead of it.
        subsurface.set_sync();
        subsurface.set_position(-(MARGIN as i32), -(MARGIN as i32));
        // The shadow takes no input: a pointer over it reaches what is below.
        let region = compositor.create_region(&qh, ());
        surface.set_input_region(Some(&region));
        region.destroy();
        surface.commit();
        let _ = connection.flush();
        Some(Shadow {
            connection,
            queue,
            shm,
            surface,
            subsurface,
            buffer: None,
            drawn: None,
        })
    }

    /// Bring the shadow in line with the window. Called before each frame is
    /// presented, so a change lands in the same commit as the frame.
    pub fn update(&mut self, window: &Window, floating: bool) {
        // Buffer releases and the like, which nothing here needs.
        let _ = self.queue.dispatch_pending(&mut State);
        let look = floating
            .then(|| {
                let scale = window.scale_factor();
                let size = window.inner_size().to_logical::<f64>(scale);
                Look {
                    width: size.width.round() as u32,
                    height: size.height.round() as u32,
                    scale: scale.ceil().max(1.0) as u32,
                    focused: window.has_focus(),
                }
            })
            .filter(|look| look.width > 0 && look.height > 0);
        if look == self.drawn {
            return;
        }
        self.drawn = look;
        let previous = self.buffer.take();
        match look.and_then(|look| Some((look, self.draw(look)?))) {
            Some((look, buffer)) => {
                self.surface.set_buffer_scale(look.scale as i32);
                self.surface.attach(Some(&buffer), 0, 0);
                self.surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
                self.buffer = Some(buffer);
            },
            None => self.surface.attach(None, 0, 0),
        }
        self.surface.commit();
        // A shared-memory buffer is copied when its commit is applied, and the
        // window's next commit applies this one, so the old buffer can go.
        if let Some(previous) = previous {
            previous.destroy();
        }
        let _ = self.connection.flush();
    }

    /// The shadow for `look`, in a new shared-memory buffer.
    fn draw(&self, look: Look) -> Option<WlBuffer> {
        let width = (look.width + 2 * MARGIN) * look.scale;
        let height = (look.height + 2 * MARGIN) * look.scale;
        let stride = width * 4;
        let length = (stride * height) as usize;
        let file = memfd()?;
        file.set_len(length as u64).ok()?;
        // SAFETY: a fresh, zeroed file of exactly `length` bytes, mapped here
        // and unmapped before this returns.
        unsafe {
            let address = libc::mmap(
                std::ptr::null_mut(),
                length,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                file.as_raw_fd(),
                0,
            );
            if address == libc::MAP_FAILED {
                return None;
            }
            paint(
                std::slice::from_raw_parts_mut(address.cast::<u8>(), length),
                look,
            );
            libc::munmap(address, length);
        }

        let qh = self.queue.handle();
        let pool = self.shm.create_pool(file.as_fd(), length as i32, &qh, ());
        let buffer = pool.create_buffer(
            0,
            width as i32,
            height as i32,
            stride as i32,
            Format::Argb8888,
            &qh,
            (),
        );
        pool.destroy();
        Some(buffer)
    }
}

impl Drop for Shadow {
    fn drop(&mut self) {
        self.subsurface.destroy();
        self.surface.destroy();
        if let Some(buffer) = self.buffer.take() {
            buffer.destroy();
        }
        let _ = self.connection.flush();
    }
}

fn memfd() -> Option<std::fs::File> {
    // SAFETY: a plain syscall with a valid name. The descriptor is owned by
    // the `File` from here on.
    unsafe {
        let fd = libc::memfd_create(c"heion-shadow".as_ptr(), libc::MFD_CLOEXEC);
        (fd >= 0).then(|| std::fs::File::from_raw_fd(fd))
    }
}

/// Paint the shadow around a `look.width` × `look.height` window whose top
/// left is at (`MARGIN`, `MARGIN`). Black and premultiplied, so only the alpha
/// byte is ever written; the buffer starts out zeroed.
fn paint(pixels: &mut [u8], look: Look) {
    let scale = look.scale as f32;
    let width = (look.width + 2 * MARGIN) * look.scale;
    let height = (look.height + 2 * MARGIN) * look.scale;
    let layers: &[Layer] = if look.focused { &FOCUSED } else { &BACKDROP };
    // Every layer is the window's rounded rectangle grown by its spread, so
    // its edge is a fixed distance from the window's own: one table of
    // opacity by distance outside the window serves the whole shadow.
    let step = 1.0 / (4.0 * scale);
    let table: Vec<f32> = (0..=((MARGIN as f32 + 1.0) / step) as usize)
        .map(|index| opacity(index as f32 * step, layers))
        .collect();
    let lookup = |distance: f32| {
        table
            .get((distance.max(0.0) / step) as usize)
            .copied()
            .unwrap_or(0.0)
    };

    let half = (look.width as f32 / 2.0, look.height as f32 / 2.0);
    let centre = (MARGIN as f32 + half.0, MARGIN as f32 + half.1);
    let radius = crate::theme::LINUX_WINDOW_RADIUS.min(half.0).min(half.1);
    // Rows and columns further inside the window than this have nothing to
    // draw, so only the ends of the middle rows are visited.
    let reach = ((MARGIN as f32 + radius + 1.0) * scale).ceil() as u32;
    for y in 0..height {
        let py = (y as f32 + 0.5) / scale;
        let row = &mut pixels[(y * width * 4) as usize..((y + 1) * width * 4) as usize];
        let mut paint_x = |x: u32| {
            let px = (x as f32 + 0.5) / scale;
            // Signed distance from the window's rounded rectangle, positive
            // outside it.
            let qx = (px - centre.0).abs() - (half.0 - radius);
            let qy = (py - centre.1).abs() - (half.1 - radius);
            let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
            let distance = outside + qx.max(qy).min(0.0) - radius;
            // Outside the window only, the way `box-shadow` is clipped, with a
            // pixel of coverage across the edge so the corner stays smooth.
            let coverage = (distance * scale + 0.5).clamp(0.0, 1.0);
            let alpha = lookup(distance) * coverage;
            row[(x * 4 + 3) as usize] = (alpha * 255.0).round() as u8;
        };
        if y < reach || y >= height.saturating_sub(reach) {
            (0..width).for_each(&mut paint_x);
        } else {
            let band = reach.min(width);
            (0..band).for_each(&mut paint_x);
            (width.saturating_sub(band).max(band)..width).for_each(&mut paint_x);
        }
    }
}

/// The shadow's opacity `distance` logical pixels outside the window.
fn opacity(distance: f32, layers: &[Layer]) -> f32 {
    let clear: f32 = layers
        .iter()
        .map(|layer| {
            let past = distance - layer.spread;
            let cover = if layer.blur <= 0.0 {
                (0.5 - past).clamp(0.0, 1.0)
            } else {
                // CSS blurs with a Gaussian whose standard deviation is half
                // the blur radius.
                let sigma = layer.blur / 2.0;
                0.5 * erfc(past / (sigma * std::f32::consts::SQRT_2))
            };
            1.0 - layer.alpha * cover
        })
        .product();
    1.0 - clear
}

/// The complementary error function, to within 1.2e-7 (Numerical Recipes'
/// Chebyshev fit), far finer than a byte of alpha.
fn erfc(x: f32) -> f32 {
    let z = f64::from(x.abs());
    let t = 1.0 / (1.0 + 0.5 * z);
    let r = t
        * (-z * z - 1.265_512_23
            + t * (1.000_023_68
                + t * (0.374_091_96
                    + t * (0.096_784_18
                        + t * (-0.186_288_06
                            + t * (0.278_868_07
                                + t * (-1.135_203_98
                                    + t * (1.488_515_87
                                        + t * (-0.822_152_23 + t * 0.170_872_77)))))))))
            .exp();
    (if x >= 0.0 { r } else { 2.0 - r }) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erfc_matches_known_values() {
        assert!((erfc(0.0) - 1.0).abs() < 1e-6);
        assert!((erfc(1.0) - 0.157_299_2).abs() < 1e-6);
        assert!((erfc(-1.0) - 1.842_700_8).abs() < 1e-6);
    }

    #[test]
    fn the_shadow_fades_out_inside_the_margin() {
        assert!(opacity(0.5, &FOCUSED) > 0.1);
        assert!(opacity(MARGIN as f32, &FOCUSED) < 0.5 / 255.0);
        assert!(opacity(MARGIN as f32, &BACKDROP) < 0.5 / 255.0);
    }

    #[test]
    fn nothing_is_drawn_under_the_window() {
        let look = Look {
            width: 100,
            height: 80,
            scale: 1,
            focused: true,
        };
        let width = look.width + 2 * MARGIN;
        let height = look.height + 2 * MARGIN;
        let mut pixels = vec![0; (width * height * 4) as usize];
        paint(&mut pixels, look);
        let at = |x: u32, y: u32| pixels[((y * width + x) * 4 + 3) as usize];
        // The middle of the window, and just inside its straight edge.
        assert_eq!(at(MARGIN + 50, MARGIN + 40), 0);
        assert_eq!(at(MARGIN + 1, MARGIN + 40), 0);
        // Just outside its edge, and well clear of it.
        assert!(at(MARGIN - 1, MARGIN + 40) > 20);
        assert_eq!(at(0, 0), 0);
        // Inside the square corner but outside the rounded one: shadow.
        assert!(at(MARGIN + 1, MARGIN + 1) > 0);
    }
}
