//! A pull-driven, silent movie. One worker owns the entire native decoder.
//! A drawn frame asks for the next one, so even a busy UI can queue at most
//! one request and an invisible New Tab stops decoding on its own.

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};

const IDLE: Duration = Duration::from_millis(300);

unsafe extern "C" {
    fn heion_aerial_open(
        path: *const c_char,
        start: f64,
        width: *mut usize,
        height: *mut usize,
        fps: *mut f32,
    ) -> *mut c_void;
    fn heion_aerial_read(movie: *mut c_void, rgba: *mut u8, capacity: usize) -> i32;
    fn heion_aerial_close(movie: *mut c_void);
}

struct Reader {
    movie: NonNull<c_void>,
    size: [usize; 2],
    fps: f64,
}

impl Reader {
    fn open(path: &CStr, start: f64) -> Result<Self, ()> {
        let (mut width, mut height, mut fps) = (0, 0, 0.0);
        // SAFETY: the local file name and output slots live through the call.
        // The retained result stays on this thread until Drop releases it.
        let movie =
            unsafe { heion_aerial_open(path.as_ptr(), start, &mut width, &mut height, &mut fps) };
        Ok(Self {
            movie: NonNull::new(movie).ok_or(())?,
            size: [width, height],
            fps: if fps.is_finite() && fps >= 1.0 {
                f64::from(fps)
            } else {
                24.0
            },
        })
    }

    fn next(&mut self) -> Result<Option<ColorImage>, ()> {
        let mut frame = ColorImage::filled(self.size, Color32::BLACK);
        let pixels = frame.pixels_mut();
        let capacity = std::mem::size_of_val(pixels);
        // SAFETY: Color32 is four RGBA bytes. Core Image writes premultiplied
        // RGBA8 to the bounded, uniquely owned slice and retains no pointer.
        let result =
            unsafe { heion_aerial_read(self.movie.as_ptr(), pixels.as_mut_ptr().cast(), capacity) };
        match result {
            1 => Ok(Some(frame)),
            0 => Ok(None),
            _ => Err(()),
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        // SAFETY: this is the only owner of the retained native reader.
        unsafe { heion_aerial_close(self.movie.as_ptr()) };
    }
}

#[derive(Default)]
struct State {
    motion: bool,
    texture: Option<TextureHandle>,
    failed: bool,
}

pub(super) struct Player {
    state: Arc<Mutex<State>>,
    request: mpsc::SyncSender<Context>,
}

impl Player {
    pub(super) fn new(path: PathBuf) -> Self {
        let (request, frames) = mpsc::sync_channel(1);
        let state = Arc::new(Mutex::new(State::default()));
        let worker = state.clone();
        let started = std::thread::Builder::new()
            .name("aerial".to_owned())
            .spawn(move || play(path, frames, &worker));
        if started.is_err() {
            state.lock().unwrap().failed = true;
        }
        Self { state, request }
    }

    pub(super) fn frame(&mut self, ctx: &Context, motion: bool) -> Option<TextureHandle> {
        let mut state = self.state.lock().unwrap();
        state.motion = motion;
        if motion || state.texture.is_none() {
            // This player lives in egui temp data. Never retain the context
            // between frame requests, which would keep it alive indefinitely.
            let _ = self.request.try_send(ctx.clone());
        }
        state.texture.clone()
    }

    pub(super) fn failed(&self) -> bool {
        self.state.lock().unwrap().failed
    }
}

fn play(path: PathBuf, frames: mpsc::Receiver<Context>, state: &Mutex<State>) {
    let path = CString::new(path.as_os_str().as_encoded_bytes()).ok();
    let mut position = 0.0;
    let mut deadline = Instant::now();
    let mut reader = None;
    loop {
        let ctx = if reader.is_some() {
            match frames.recv_timeout(IDLE) {
                Ok(ctx) => ctx,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    // Give back the large hardware decode surfaces, keeping
                    // only the displayed texture and playback position.
                    reader = None;
                    continue;
                },
            }
        } else {
            let Ok(ctx) = frames.recv() else { return };
            ctx
        };
        std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
        let mut texture = {
            let state = state.lock().unwrap();
            if !state.motion && state.texture.is_some() {
                continue;
            }
            state.texture.clone()
        };
        let started = Instant::now();
        let Ok((frame, fps)) = read(path.as_deref(), &mut reader, &mut position) else {
            state.lock().unwrap().failed = true;
            ctx.request_repaint();
            return;
        };
        // Pull at most thirty samples a second. A 240 fps aerial therefore
        // plays at one eighth speed without decoding discarded frames.
        let interval = Duration::from_secs_f64(1.0 / fps.min(30.0));
        deadline = started + interval;
        if let Some(image) = &mut texture {
            image.set(frame, TextureOptions::LINEAR);
        } else {
            let image = ctx.load_texture("Aerial", frame, TextureOptions::LINEAR);
            state.lock().unwrap().texture = Some(image);
        }
        ctx.request_repaint();
    }
}

fn read(
    path: Option<&CStr>,
    reader: &mut Option<Reader>,
    position: &mut f64,
) -> Result<(ColorImage, f64), ()> {
    let path = path.ok_or(())?;
    if reader.is_none() {
        *reader = Some(Reader::open(path, *position)?);
    }
    let movie = reader.as_mut().unwrap();
    let frame = if let Some(frame) = movie.next()? {
        frame
    } else {
        *position = 0.0;
        *movie = Reader::open(path, *position)?;
        movie.next()?.ok_or(())?
    };
    *position += 1.0 / movie.fps;
    Ok((frame, movie.fps))
}
