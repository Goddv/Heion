//! Aerials keep their movies on disk. Opening this section reads only the
//! Mac's catalogue and the local thumbnails for the current page.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use egui::{
    Color32, Context, CursorIcon, Id, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui,
    pos2, vec2,
};

use super::catalog::Asset;
use crate::icons::{self, Icon};
use crate::l10n::{message, text as tr};
use crate::settings::NewTabBackground;
use crate::theme::{Palette, Tier};
use crate::ui::{ChromeContext, UiAction};
use crate::widgets::{action_button, label_button};

const PER_PAGE: usize = 6;

#[derive(Clone, Default)]
struct Picker {
    page: usize,
    previews: Vec<Preview>,
    confirm: Option<Asset>,
    download: Option<Arc<Download>>,
    error: Option<String>,
}

fn id() -> Id {
    Id::unique("heion_aerial_picker")
}

#[derive(Clone)]
struct Preview {
    local: bool,
    image: Arc<OnceLock<TextureHandle>>,
}

/// Sonoma ships square HEIC posters. Decode and crop them on the existing
/// thumbnail worker without opening a movie or writing a temporary file.
fn heic_poster(path: &Path) -> Option<egui::ColorImage> {
    use std::ffi::{CString, c_char};

    unsafe extern "C" {
        fn heion_aerial_poster(
            path: *const c_char,
            rgba: *mut u8,
            width: usize,
            height: usize,
        ) -> i32;
    }

    let path = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    let [width, height] = [320, 180];
    let mut image = egui::ColorImage::filled([width, height], Color32::BLACK);
    let pixels = image.pixels_mut().as_mut_ptr().cast();
    // SAFETY: the live CString and the unique width × height RGBA8 buffer
    // outlive this synchronous call. The native reader retains neither.
    let decoded = unsafe { heion_aerial_poster(path.as_ptr(), pixels, width, height) };
    (decoded == 1).then_some(image)
}

fn thumbnail(path: &Path) -> Option<egui::ColorImage> {
    // macOS may have evicted a thumbnail since the catalogue was read.
    if !super::catalog::resident(path) {
        return None;
    }
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("heic"))
    {
        return heic_poster(path);
    }
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(48 * 1024 * 1024);
    reader.limits(limits);
    let rgb = reader.decode().ok()?.thumbnail(320, 180).into_rgb8();
    let size = [rgb.width() as usize, rgb.height() as usize];
    Some(egui::ColorImage::from_rgb(size, rgb.as_raw()))
}

/// One sequential reader per page. Weak slots let the next page discard
/// the old work and its textures even while a file is being decoded.
fn previews(ctx: &Context, assets: &[Asset]) -> Vec<Preview> {
    let mut files = Vec::new();
    let slots = assets
        .iter()
        .map(|asset| {
            let image = Arc::new(OnceLock::new());
            if let Some(path) = &asset.thumbnail {
                files.push((path.clone(), Arc::downgrade(&image)));
            }
            Preview {
                local: asset.local().is_some(),
                image,
            }
        })
        .collect();
    if !files.is_empty() {
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("aerial-previews".into())
            .spawn(move || {
                for (path, target) in files {
                    if target.strong_count() == 0 {
                        break;
                    }
                    if let Some(image) = thumbnail(&path)
                        && let Some(slot) = target.upgrade()
                    {
                        let _ = slot.set(ctx.load_texture(
                            "Aerial preview",
                            image,
                            egui::TextureOptions::LINEAR,
                        ));
                        ctx.request_repaint();
                    }
                }
            });
    }
    slots
}

/// A custom photo can change without the background enum changing.
#[derive(PartialEq)]
enum Selection {
    Aerial(String),
    Photo(Option<u64>),
    BuiltIn(NewTabBackground),
}

impl Selection {
    fn current(chrome: &ChromeContext) -> Self {
        match chrome.settings.new_tab_background {
            NewTabBackground::Aerial => Self::Aerial(chrome.settings.aerial_id.clone()),
            NewTabBackground::CustomImage => {
                Self::Photo(chrome.wallpaper.shown().map(|photo| photo.id))
            },
            other => Self::BuiltIn(other),
        }
    }
}

struct Download {
    asset: Asset,
    original: Selection,
    bytes: AtomicU64,
    cancel: AtomicBool,
    result: OnceLock<Result<(), String>>,
}

impl Download {
    fn start(ctx: &Context, asset: Asset, chrome: &ChromeContext) -> Arc<Self> {
        let job = Arc::new(Self {
            asset,
            original: Selection::current(chrome),
            bytes: AtomicU64::new(0),
            cancel: AtomicBool::new(false),
            result: OnceLock::new(),
        });
        let task = job.clone();
        let wake = ctx.clone();
        let started = std::thread::Builder::new()
            .name("aerial-download".into())
            .spawn(move || {
                let result = task.asset.download(&task.bytes, &task.cancel).map(|_| ());
                let _ = task.result.set(result);
                wake.request_repaint();
            });
        if let Err(error) = started {
            let _ = job.result.set(Err(error.to_string()));
            ctx.request_repaint();
        }
        job
    }
}

fn select(chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, asset: &Asset) {
    chrome.settings.aerial_id.clone_from(&asset.id);
    chrome.settings.new_tab_background = NewTabBackground::Aerial;
    actions.push(UiAction::PersistSettings);
}

/// Run even after the gallery closes. A later choice always wins, including
/// if the reader switches back to the original wallpaper before completion.
pub(crate) fn tick(ctx: &Context, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>) {
    ctx.data_mut(|data| {
        let state = data.get_temp_mut_or_default::<Picker>(id());
        let Some(job) = &state.download else { return };
        if job.original != Selection::current(chrome) {
            state.cancel();
            return;
        }
        if let Some(result) = job.result.get() {
            match result {
                Ok(()) => {
                    select(chrome, actions, &job.asset);
                    state.previews.clear();
                },
                Err(error) => state.error = Some(error.clone()),
            }
            state.download = None;
        }
    });
}

impl Picker {
    fn cancel(&mut self) {
        if let Some(job) = self.download.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn gallery(
        &mut self,
        ui: &mut Ui,
        chrome: &mut ChromeContext,
        actions: &mut Vec<UiAction>,
        p: &Palette,
    ) {
        let Some(assets) = super::catalog(ui.ctx()) else {
            ui.spinner();
            return;
        };
        if assets.is_empty() {
            ui.label(tr("aerial-empty"));
            return;
        }
        let pages = assets.len().div_ceil(PER_PAGE);
        // Opening the list should reveal the current wallpaper even if it
        // was selected in a previous session.
        if self.previews.is_empty()
            && chrome.settings.new_tab_background == NewTabBackground::Aerial
            && let Some(index) = assets
                .iter()
                .position(|a| a.id == chrome.settings.aerial_id)
        {
            self.page = index / PER_PAGE;
        }
        self.page = self.page.min(pages - 1);
        if pages > 1 {
            ui.horizontal(|ui| {
                let prev = icons::labelled_button(
                    ui,
                    Icon::Back,
                    16.0,
                    p,
                    self.page > 0,
                    tr("aerial-previous"),
                );
                ui.label(format!("{} / {pages}", self.page + 1));
                let next = icons::labelled_button(
                    ui,
                    Icon::Forward,
                    16.0,
                    p,
                    self.page + 1 < pages,
                    tr("aerial-next"),
                );
                if prev.clicked() || next.clicked() {
                    self.page = if prev.clicked() {
                        self.page.saturating_sub(1)
                    } else {
                        (self.page + 1).min(pages - 1)
                    };
                    self.previews.clear();
                    self.confirm = None;
                }
            });
        }
        let first = self.page * PER_PAGE;
        let visible = &assets[first..(first + PER_PAGE).min(assets.len())];
        if self.previews.is_empty() {
            self.previews = previews(ui.ctx(), visible);
        }
        const GAP: f32 = 8.0;
        let room = ui.available_width();
        let columns = if room >= 620.0 {
            6
        } else if room >= 300.0 {
            3
        } else {
            2
        };
        let width = ((room + GAP) / columns as f32 - GAP).max(1.0);
        for (row, entries) in visible.chunks(columns).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for (col, asset) in entries.iter().enumerate() {
                    let preview = &self.previews[row * columns + col];
                    let selected = preview.local
                        && chrome.settings.new_tab_background == NewTabBackground::Aerial
                        && chrome.settings.aerial_id == asset.id;
                    if tile(ui, p, asset, preview, selected, width) {
                        self.error = None;
                        if asset.local().is_some() {
                            self.cancel();
                            self.confirm = None;
                            select(chrome, actions, asset);
                        } else if self
                            .download
                            .as_ref()
                            .is_none_or(|job| job.asset.id != asset.id)
                        {
                            self.confirm = Some(asset.clone());
                        }
                    }
                }
            });
        }
    }
}

fn download_label(asset: &Asset) -> String {
    message("aerial-download", [("name", asset.name.clone().into())])
}

fn tile(
    ui: &mut Ui,
    p: &Palette,
    asset: &Asset,
    preview: &Preview,
    selected: bool,
    width: f32,
) -> bool {
    let (bounds, response) =
        ui.allocate_exact_size(vec2(width, width * 0.5625 + 21.0), Sense::click());
    let rect = bounds.with_max_y(bounds.bottom() - 21.0).shrink(2.0);
    let radius = p.corner(Tier::Row);
    let painter = ui.painter();
    if let Some(texture) = preview.image.get() {
        let uv = crate::newtab_wallpaper::in_view(texture.resolution_vec2(), rect.size(), [0.5; 2]);
        painter.add(
            egui::epaint::RectShape::filled(rect, radius, Color32::WHITE)
                .with_texture(texture.id(), uv),
        );
    } else {
        painter.rect_filled(rect, radius, p.surface_hover);
        icons::draw_icon(
            painter,
            Rect::from_center_size(rect.center(), vec2(20.0, 20.0)),
            Icon::Mountains,
            p.text_muted,
        );
    }
    if selected || response.hovered() || response.has_focus() {
        painter.rect_stroke(
            rect.expand(1.5),
            radius,
            Stroke::new(if selected { 2.0 } else { 1.5 }, p.accent_ink()),
            StrokeKind::Inside,
        );
    }
    if selected || !preview.local {
        let centre = rect.right_top() + vec2(-12.0, 12.0);
        let (icon, fill, ink) = if selected {
            (Icon::Check, p.accent, p.ink_on(p.accent).0)
        } else {
            (
                Icon::Download,
                Color32::from_black_alpha(180),
                Color32::WHITE,
            )
        };
        painter.circle_filled(centre, 9.0, fill);
        icons::draw_icon(
            painter,
            Rect::from_center_size(centre, vec2(12.0, 12.0)),
            icon,
            ink,
        );
    }
    let mut job = egui::text::LayoutJob::simple_singleline(
        asset.name.clone(),
        egui::FontId::proportional(12.0),
        p.text,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((width - 6.0).max(1.0));
    let name = painter.layout_job(job);
    painter.galley(
        pos2(
            bounds.left() + 3.0,
            bounds.bottom() - 10.0 - name.size().y * 0.5,
        ),
        name,
        p.text,
    );
    let label = if preview.local {
        asset.name.clone()
    } else {
        download_label(asset)
    };
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &label));
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(label)
        .clicked()
}

pub(crate) fn draw(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    palette: &Palette,
) {
    let mut state = ui
        .ctx()
        .data_mut(|data| data.remove_temp::<Picker>(id()))
        .unwrap_or_default();
    let section = egui::CollapsingHeader::new(tr("aerial-title"))
        .id_salt("aerials")
        .wrap_mode(egui::TextWrapMode::Truncate)
        .show_unindented(ui, |ui| state.gallery(ui, chrome, actions, palette));
    if section.header_response.has_focus() {
        icons::paint_focus(ui, palette, section.header_response.rect, Tier::Control);
    }
    if section.body_returned.is_none() {
        state.previews.clear();
        state.confirm = None;
    }
    if let Some(asset) = state.confirm.take() {
        if action_button(ui, palette, Icon::Download, &download_label(&asset), true).clicked() {
            state.cancel();
            state.download = Some(Download::start(ui.ctx(), asset, chrome));
        } else if !label_button(ui, palette, tr("common-cancel"), 28.0, 22.0, false).clicked() {
            state.confirm = Some(asset);
        }
    }
    if let Some(job) = &state.download {
        ui.ctx().request_repaint_after(Duration::from_millis(200));
        ui.label(&job.asset.name);
        let cancel = ui
            .horizontal_wrapped(|ui| {
                if palette.material.animation > 0.0 {
                    ui.spinner();
                }
                ui.label(crate::downloads::format_bytes(
                    job.bytes.load(Ordering::Relaxed),
                ));
                label_button(ui, palette, tr("common-cancel"), 28.0, 22.0, false).clicked()
            })
            .inner;
        if cancel {
            state.cancel();
        }
    }
    if let Some(error) = &state.error {
        let text = message("chrome-download-failed", [("error", error.clone().into())]);
        ui.label(RichText::new(text).color(palette.danger));
    }
    ui.ctx().data_mut(|data| data.insert_temp(id(), state));
}

#[test]
fn installed_sonoma_posters_decode_into_nonuniform_tiles() {
    let root = Path::new("/System/Library/Desktop Pictures/.thumbnails");
    for variant in ["Light", "Dark"] {
        let poster = root.join(format!("Sonoma {variant}.heic"));
        if super::catalog::resident(&poster) {
            let image = thumbnail(&poster).expect("a local Sonoma poster");
            let pixels = image.pixels();
            assert_eq!(pixels.len(), 320 * 180);
            assert!(pixels.iter().any(|pixel| *pixel != pixels[0]));
        }
    }
}
