//! Aerials stay in the same compositor as the other New Tab scenes. This
//! keeps their crop, rounded mask and the glass above them in sync.
mod catalog;
pub(crate) mod picker;
mod player;

use std::sync::{Arc, Mutex, OnceLock};

use egui::{Color32, Context, CornerRadius, Id, Painter, Rect, TextureHandle, epaint::RectShape};

use crate::theme::Palette;
use catalog::Asset;
use player::Player;

fn catalog(ctx: &Context) -> Option<Arc<Vec<Asset>>> {
    type Catalog = Arc<OnceLock<Arc<Vec<Asset>>>>;
    let mut start = false;
    let slot = ctx.data_mut(|data| {
        data.get_temp_mut_or_insert_with(Id::unique("aerial_catalog"), || {
            start = true;
            Catalog::default()
        })
        .clone()
    });
    if start {
        let (worker, ctx) = (slot.clone(), ctx.clone());
        if let Err(error) = std::thread::Builder::new()
            .name("aerial catalog".into())
            .spawn(move || {
                let _ = worker.set(Arc::new(catalog::load()));
                ctx.request_repaint();
            })
        {
            log::warn!("Aerial catalog: {error}");
            let _ = slot.set(Arc::default());
        }
    }
    slot.get().cloned()
}

struct Playback {
    id: String,
    player: Player,
}

type Current = Arc<Mutex<Option<Playback>>>;

fn current(ctx: &Context) -> Current {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Current>(Id::unique("aerial_playback"))
            .clone()
    })
}

/// A preview in Settings may appear before the first New Tab. Use the same
/// decoder for both, and release it when switching to another backdrop.
pub(crate) fn selected(ctx: &Context, id: Option<&str>) {
    let key = Id::unique("aerial_selection");
    ctx.data_mut(|data| {
        if data.get_temp::<Arc<str>>(key).as_deref() == id {
            return;
        }
        data.remove::<Current>(Id::unique("aerial_playback"));
        data.remove::<TextureHandle>(Id::unique("aerial_still"));
        if let Some(id) = id {
            data.insert_temp(key, Arc::<str>::from(id));
        } else {
            data.remove::<Arc<str>>(key);
        }
    });
}

/// Losing keyboard focus does not mean the scenery is hidden. macOS
/// reports actual visibility separately, including minimization.
pub(crate) fn set_occluded(ctx: &Context, hidden: bool) {
    ctx.data_mut(|data| data.insert_temp(Id::unique("aerial_hidden"), hidden));
}

fn frame(ctx: &Context, id: &str, motion: bool) -> Option<TextureHandle> {
    let current = current(ctx);
    let mut slot = current.lock().ok()?;
    if slot.as_ref().is_none_or(|playing| playing.id != id) {
        // Only a known, resident catalog item can start playback. An evicted
        // cache entry must be explicitly downloaded again in the picker.
        let items = catalog(ctx)?;
        let file = items.iter().find(|asset| asset.id == id)?.local()?;
        *slot = Some(Playback {
            id: id.to_owned(),
            player: Player::new(file),
        });
    }
    let player = &mut slot.as_mut()?.player;
    if player.failed() {
        return None;
    }
    let hidden = ctx.data(|data| data.get_temp::<bool>(Id::unique("aerial_hidden"))) == Some(true);
    player.frame(ctx, motion && !hidden)
}

fn paint_frame(painter: &Painter, rect: Rect, corners: CornerRadius, texture: &TextureHandle) {
    let uv = crate::newtab_wallpaper::in_view(texture.resolution_vec2(), rect.size(), [0.5; 2]);
    painter.add(RectShape::filled(rect, corners, Color32::WHITE).with_texture(texture.id(), uv));
}

pub(crate) fn paint(
    painter: &Painter,
    rect: Rect,
    corners: CornerRadius,
    p: &Palette,
    id: &str,
    motion: bool,
) {
    let Some(texture) = frame(painter.ctx(), id, motion) else {
        fallback(painter, rect, corners, p);
        return;
    };
    painter
        .ctx()
        .data_mut(|data| data.insert_temp(Id::unique("aerial_still"), texture.clone()));
    paint_frame(painter, rect, corners, &texture);
}

/// A miniature must never start another decoder or resume a suspended one.
pub(crate) fn preview(painter: &Painter, rect: Rect, corners: CornerRadius, p: &Palette) {
    let ctx = painter.ctx();
    let still = ctx.data(|data| data.get_temp::<TextureHandle>(Id::unique("aerial_still")));
    if let Some(texture) = still.or_else(|| {
        let id = ctx.data(|data| data.get_temp::<Arc<str>>(Id::unique("aerial_selection")))?;
        frame(ctx, &id, false)
    }) {
        paint_frame(painter, rect, corners, &texture);
    } else {
        fallback(painter, rect, corners, p);
    }
}

fn fallback(painter: &Painter, rect: Rect, corners: CornerRadius, p: &Palette) {
    crate::newtab::paint_thumbnail(
        painter,
        rect,
        corners,
        p,
        crate::settings::NewTabBackground::Fjord,
        None,
    );
}
