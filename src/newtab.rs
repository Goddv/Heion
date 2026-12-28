//! Native New Tab dashboard. The browser owns search, and the profile owns
//! the cards' data so the page needs no network requests of its own.

use std::time::Duration;

use egui::{
    Color32, CursorIcon, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2,
    vec2,
};

use crate::engines;
use crate::glass::{self, Glass};
use crate::grain;
use crate::grid::{Cell, Metrics};
use crate::icons::{self, Icon};
use crate::l10n::text as tr;
use crate::newtab_custom::{self as custom, Block, CustomWidget};
use crate::newtab_hero::{self as hero, Plan, Stand};
use crate::newtab_widgets::{self as widgets, Kind, Widget};
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
use crate::overlay_glass::ComboBoxGlassExt as _;
use crate::overlay_glass::{self, Role, Surface};
use crate::rim::{self, Light};
use crate::scene::{self, Look, Moment, Scene};
use crate::settings::{NewTabBackground, SearchEngine};
use crate::theme::{self, Palette, Tier, Translucency};
use crate::ui::{ChromeContext, UiAction};
use crate::widgets::Controls as _;

const GAP: f32 = 16.0;

fn editing_id() -> Id {
    Id::unique("new_tab_edit_widgets")
}

fn reveal_id() -> Id {
    Id::unique("new_tab_reveal_widget")
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub fn reveal_created(ctx: &egui::Context, id: u64) {
    ctx.data_mut(|data| {
        data.remove::<bool>(editing_id());
        data.insert_temp(reveal_id(), id);
    });
}

pub fn draw(
    root: &mut Ui,
    chrome: &mut ChromeContext,
    page: Rect,
    content: Rect,
    actions: &mut Vec<UiAction>,
) {
    let background = if chrome.settings.new_tab_background == NewTabBackground::CustomImage
        && chrome.wallpaper.photo().is_none()
    {
        NewTabBackground::Grid
    } else {
        chrome.settings.new_tab_background
    };
    let palette = page_palette(chrome, background);
    let has_wallpaper = background.pictured(palette.dark);

    let viewport = content.shrink2(vec2(0.0, 12.0));
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    let can_create = content.height() >= 250.0
        && content.width() >= 190.0
        && (chrome.widget_composer.tab.is_some()
            || crate::macos_sheet::widget_available()
                // Over the fjord it goes with the cards it makes, and leaves
                // only the landscape.
                && (chrome.settings.new_tab_show_widgets
                    || background != NewTabBackground::Fjord));
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    let viewport = if can_create {
        viewport.with_max_y(viewport.bottom() - 65.0)
    } else {
        viewport
    };
    let width = dashboard_width(viewport.width());
    let area = Rect::from_center_size(viewport.center(), vec2(width, viewport.height()));
    let stage = Stage::new(root, chrome, &palette, background, page, area);
    backdrop(root, chrome, page, content, &palette, background, &stage);
    if content.width() < 140.0 || content.height() < 80.0 {
        return;
    }

    let mut dashboard = root.new_child(UiBuilder::new().id_salt("newtab_dashboard").max_rect(area));
    // Keep the gutters available for paint. The column controls layout, while
    // the wider clip allows the outer cards' shadows to fade out into the page.
    dashboard.set_clip_rect(root.clip_rect().intersect(viewport));
    *dashboard.visuals_mut() = theme::visuals(&palette);
    egui::ScrollArea::vertical()
        .id_salt("newtab_scroll")
        .max_height(area.height())
        .auto_shrink([false, false])
        .show(&mut dashboard, |ui| {
            let width = ui.available_width();
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(chrome.window_controls_room(content));
            header(ui, chrome, &palette, width, has_wallpaper, &stage, actions);
            let style = hero::Style {
                ink: if stage.land {
                    hero::sky_ink(stage.look.day)
                } else {
                    hero::bare_ink(&palette, has_wallpaper)
                },
                shade: has_wallpaper.then(|| palette.ink_on(Color32::WHITE).0),
                glow: (background.scene().is_some() && !stage.land && palette.dark)
                    .then_some(stage.look.tint[0]),
                weight: match () {
                    () if stage.wave => 700.0,
                    () if has_wallpaper => 300.0,
                    () if stage.land && palette.dark => 200.0,
                    () if stage.land => 240.0,
                    () if palette.dark => 100.0,
                    () => 170.0,
                },
                left: stage.wave,
                plain: stage.land,
            };
            if let Some(split) = stage.split {
                beside(ui, chrome, &palette, &stage, split, style, actions);
                return;
            }
            let plan = stage.plan;
            ui.add_space(plan.above);
            let (rect, _) =
                ui.allocate_exact_size(vec2(width, hero::hero_height(plan.clock)), Sense::hover());
            let field = hero::draw(ui, rect, plan.clock, style, &stage.moment);
            search(ui, chrome, &palette, field, &stage, actions);
            if chrome.settings.new_tab_show_widgets {
                ui.add_space(plan.below);
                cards(ui, chrome, &palette, width, &stage, actions);
                // Leave space for the final row's shadow at the bottom of the
                // scroll range.
                ui.add_space(foot(&palette));
            }
        });
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    if can_create {
        draw_widget_composer(root, chrome.widget_composer, content, &palette, actions);
    }
}

/// The palette a page over `background` is drawn in: its surfaces are made of
/// what suits the background, whatever the rest of the browser's are made of.
pub(crate) fn page_palette(chrome: &ChromeContext, background: NewTabBackground) -> Palette {
    let material = if chrome.native_glass.reduce_transparency {
        Translucency::Solid
    } else {
        background.material()
    };
    let mut palette = chrome.palette.with_translucency(material);
    palette.material.animation = chrome.palette.material.animation;
    palette
}

/// The room the last row of cards needs under it: for its shadow, and for a
/// row that stands along a curve to come down into.
fn foot(palette: &Palette) -> f32 {
    let reach = palette.material.shadow_reach
        + f32::from(Role::DashboardCard.radius()) * palette.material.shadow_reach_per_radius;
    reach.ceil().max(10.0)
}

/// How this frame of the page is put together, worked out before any of it is
/// drawn: the scene is painted first and has to know where the rest will go.
struct Stage {
    moment: Moment,
    light: Light,
    plan: Plan,
    /// Over the wave, set from the left in a heavy face.
    wave: bool,
    /// Over the fjord, set plainly in its sky, with nothing else up there.
    land: bool,
    split: Option<Split>,
    stand: Stand,
    columns: u8,
    /// The scene behind the page.
    look: Look,
    page: egui::Vec2,
}

/// The two halves of the page, where the cards stand beside the clock.
#[derive(Clone, Copy)]
struct Split {
    left: f32,
    right: f32,
    /// From the top of the page down to the foot of its header, and in all.
    head: f32,
    room: f32,
}

/// The scene behind the new tab page, which setup shares.
pub(crate) fn scene_id() -> Id {
    Id::unique("new_tab_scene")
}

impl Stage {
    fn new(
        ui: &Ui,
        chrome: &ChromeContext,
        palette: &Palette,
        background: NewTabBackground,
        page: Rect,
        area: Rect,
    ) -> Self {
        let scene = background.scene();
        let wave = scene == Some(Scene::Wave);
        let land = scene == Some(Scene::Fjord);
        let motion = chrome.settings.new_tab_animate_background && palette.material.animation > 0.0;
        let key = chrome
            .browser
            .active_tab
            .map_or(0, crate::state::TabId::get);
        let moment = match scene {
            Some(_) => scene::advance(ui, scene_id(), page, key, motion),
            // The page still comes together over a background that is still.
            None => scene::arrive(ui, scene_id(), key, motion),
        };
        let head = chrome.window_controls_room(page) + HEADER;
        let shown = chrome.settings.new_tab_show_widgets;
        let split = (wave && shown && area.width() >= 860.0).then(|| {
            let right = (area.width() * 0.44).clamp(390.0, 540.0);
            Split {
                left: area.width() - right - 36.0,
                right,
                head,
                room: area.height(),
            }
        });
        let columns = split.map_or_else(|| columns_for_width(area.width()), |_| 6);
        let placed = if shown {
            widgets::arrange(&custom::tiles(chrome.settings), columns)
        } else {
            Vec::new()
        };
        let stand = stand(scene, split.is_some(), &placed, columns);
        let mut cards = board_height(
            split.map_or(area.width(), |split| split.right),
            columns,
            &placed,
        );
        if cards > 0.0 {
            cards += foot(palette);
            if stand == Stand::Curve {
                cards += stand.offset(
                    Rect::from_center_size(
                        pos2(area.width() * 0.5 - area.width() / 8.0, 0.0),
                        egui::Vec2::ZERO,
                    ),
                    0.0,
                    page.size(),
                );
            }
        }
        let lay_out = if land { Plan::over_land } else { Plan::new };
        let mut plan = lay_out(area.height(), area.width(), head, cards);
        plan.rim += area.top() - page.top();
        // The planet moves to make room rather than jumping to it, and comes
        // here from wherever setup left it.
        let part = |name, to, pace| scene::glide(ui, name, to, pace, motion);
        let mut look = Look::new(
            scene.unwrap_or(Scene::Horizon),
            palette.dark,
            palette.accent,
            part("follow", FOLLOW, 3.0),
            part("rim", plan.rim, 5.5),
        );
        look.zoom = part("zoom", 1.0, 4.0);
        look.sun = part("sun", 0.0, 2.2);
        look.day = part("day", look.day, 6.0);
        Self {
            moment,
            light: Light::follow(ui, palette, palette.accent),
            plan,
            wave,
            land,
            split,
            stand,
            columns,
            look,
            page: page.size(),
        }
    }
}

/// How much of the scenes' light takes the accent's colour below its top, at
/// night. By day all of it does.
const FOLLOW: f32 = 0.12;
/// The header's height.
const HEADER: f32 = 40.0;

/// How the cards stand. They only leave the grid where that cannot push one
/// into another: along a curve in a single row, and in two columns when every
/// card keeps to one of them.
fn stand(scene: Option<Scene>, split: bool, placed: &[Widget], columns: u8) -> Stand {
    let half = columns / 2;
    if split {
        let apart = placed
            .iter()
            .all(|card| card.cell.col >= half || card.cell.col + card.span.w <= half);
        if apart { Stand::Stagger } else { Stand::Level }
    } else if scene == Some(Scene::Horizon)
        && columns == widgets::COLUMNS
        && placed
            .iter()
            .all(|card| card.cell.row == placed[0].cell.row)
    {
        Stand::Curve
    } else {
        Stand::Level
    }
}

/// How high the cards are together on a board this wide.
fn board_height(width: f32, columns: u8, placed: &[Widget]) -> f32 {
    let rows = placed
        .iter()
        .map(|widget| widget.cell.row + widget.span.h)
        .max()
        .unwrap_or(0);
    let cell = (width - GAP * f32::from(columns - 1)) / f32::from(columns);
    cell * f32::from(rows) + GAP * f32::from(rows.saturating_sub(1))
}

/// The clock and the search field on the left, the cards on the right.
fn beside(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    stage: &Stage,
    split: Split,
    style: hero::Style,
    actions: &mut Vec<UiAction>,
) {
    let placed = widgets::arrange(&custom::tiles(chrome.settings), stage.columns);
    let mut board = board_height(split.right, stage.columns, &placed);
    if stage.stand == Stand::Stagger {
        board += hero::STAGGER;
    }
    let clock =
        (((split.left * 0.36).min(split.room * 0.34) / 8.0).floor() * 8.0).clamp(72.0, 208.0);
    let words = hero::hero_height(clock);
    let foot = foot(palette);
    let room = (split.room - split.head).max(board.max(words) + foot + 16.0);
    let top = ui.cursor().top();
    let left = ui.cursor().left();
    // A little above the middle, where a page's middle looks to be.
    let words_at = Rect::from_min_size(
        pos2(left, top + (room - words) * 0.46),
        vec2(split.left, words),
    );
    let field = hero::draw(ui, words_at, clock, style, &stage.moment);
    search(ui, chrome, palette, field, stage, actions);
    let board_at = Rect::from_min_size(
        pos2(
            left + split.left + 36.0,
            top + ((room - foot - board) * 0.5).max(8.0),
        ),
        vec2(split.right, board),
    );
    let mut right = ui.new_child(UiBuilder::new().id_salt("newtab_beside").max_rect(board_at));
    right.spacing_mut().item_spacing.y = 0.0;
    cards(&mut right, chrome, palette, split.right, stage, actions);
    let used = right.min_rect().bottom() + foot;
    ui.allocate_rect(
        Rect::from_min_max(
            pos2(left, top),
            pos2(board_at.right(), used.max(top + room)),
        ),
        Sense::hover(),
    );
}

/// The new tab page's column: the window less its margins, up to 1040
/// points, then growing by half of any room beyond that, up to 1320, so a
/// large window gets larger widgets rather than a wider frame of nothing.
fn dashboard_width(width: f32) -> f32 {
    let room = width - 2.0 * (width * 0.045).clamp(18.0, 48.0);
    room.min(1040.0 + (room - 1040.0).max(0.0) * 0.5)
        .min(1320.0)
}

fn columns_for_width(width: f32) -> u8 {
    if width >= 770.0 {
        widgets::COLUMNS
    } else if width >= 490.0 {
        8
    } else {
        ((width + GAP) / 76.0).floor().clamp(2.0, 6.0) as u8
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn draw_widget_composer(
    ui: &mut Ui,
    composer: &mut crate::widget_composer::Composer,
    content: Rect,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    use crate::widget_composer::{Dictation, PROMPT_LIMIT};

    let open = composer.tab.is_some();
    let progress = ui.ctx().animate_bool_with_time(
        Id::unique("newtab_widget_composer_morph"),
        open,
        0.24 * palette.material.animation,
    );
    let max_width = (content.width() - 24.0).min(660.0);
    let width = egui::lerp(198.0_f32.min(max_width)..=max_width, progress);
    let height = egui::lerp(44.0..=54.0, progress);
    let rect = Rect::from_center_size(
        pos2(content.center().x, content.bottom() - 21.0 - height / 2.0),
        vec2(width, height),
    );
    let surface = glass_surface(ui, rect, palette, Role::SearchPill);
    if !open && progress < 0.35 {
        let left = rect.shrink(4.0).with_max_x(rect.center().x - 2.0);
        let right = rect.shrink(4.0).with_min_x(rect.center().x + 2.0);
        let speak = tr("newtab-composer-speak");
        let write = tr("newtab-composer-write");
        for (bounds, label, icon, speak) in [
            (left, speak, Icon::Microphone, true),
            (right, write, Icon::Pencil, false),
        ] {
            let target = button(
                ui,
                bounds,
                ("widget_composer_choice", speak),
                label,
                palette,
            )
            .on_hover_text(tr(if speak {
                "newtab-composer-speak-help"
            } else {
                "newtab-composer-write-help"
            }));
            if width > 166.0 {
                draw_icon(
                    ui,
                    bounds.left_center() + vec2(15.0, 0.0),
                    icon,
                    palette.accent_ink(),
                );
                centered_text(
                    ui,
                    bounds.with_min_x(bounds.left() + 25.0),
                    label,
                    13.0,
                    palette.text,
                );
            } else {
                draw_icon(ui, bounds.center(), icon, palette.text);
            }
            if target.clicked() {
                actions.push(UiAction::OpenWidgetComposer { speak });
            }
        }
        ui.painter().line_segment(
            [
                rect.center() - vec2(0.0, 10.0),
                rect.center() + vec2(0.0, 10.0),
            ],
            Stroke::new(1.0, palette.border),
        );
    } else if open && (progress > 0.68 || width == max_width) {
        let busy = composer.busy();
        let dismiss =
            Rect::from_center_size(rect.left_center() + vec2(24.0, 0.0), vec2(34.0, 34.0));
        let closing = button(
            ui,
            dismiss,
            "close_widget_composer",
            tr("common-close"),
            palette,
        )
        .on_hover_text(tr("common-close"))
        .clicked();
        draw_icon(ui, dismiss.center(), Icon::Close, palette.text_muted);
        if closing
            || ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            actions.push(UiAction::CloseWidgetComposer);
        }
        let submit_width = if width >= 370.0 { 105.0 } else { 36.0 };
        let submit = Rect::from_min_size(
            pos2(rect.right() - submit_width - 8.0, rect.center().y - 18.0),
            vec2(submit_width, 36.0),
        );
        let mic = Rect::from_center_size(submit.left_center() - vec2(20.0, 0.0), vec2(34.0, 34.0));
        let listening = composer.dictation.is_some();
        let voice_label = tr(if listening {
            "newtab-dictation-stop"
        } else {
            "newtab-composer-speak"
        });
        let voice_icon = if listening {
            Icon::Square
        } else {
            Icon::Microphone
        };
        let voice_enabled =
            !composer.generation && composer.dictation != Some(Dictation::Finishing);
        if voice_enabled
            && button(ui, mic, "widget_composer_mic", voice_label, palette)
                .on_hover_text(voice_label)
                .clicked()
        {
            actions.push(if listening {
                UiAction::StopWidgetDictation
            } else {
                UiAction::StartWidgetDictation
            });
        }
        draw_icon(
            ui,
            mic.center(),
            voice_icon,
            if listening {
                palette.accent_ink()
            } else {
                palette.text_muted
            },
        );
        let field = Rect::from_min_max(
            pos2(dismiss.right() + 1.0, rect.center().y - 18.0),
            pos2(
                (mic.left() - 3.0).max(dismiss.right() + 1.0),
                rect.center().y + 18.0,
            ),
        );
        if field.width() >= 25.0 {
            let enter = if listening {
                let shown = if composer.prompt.is_empty() {
                    tr("newtab-composer-placeholder")
                } else {
                    composer.prompt.as_str()
                };
                let font = egui::TextStyle::Body.resolve(ui.style());
                let galley = ui
                    .painter()
                    .layout_no_wrap(shown.to_owned(), font, palette.text);
                let origin = pos2(
                    field.left().min(field.right() - galley.size().x),
                    field.center().y - galley.size().y / 2.0,
                );
                ui.painter()
                    .with_clip_rect(field)
                    .galley(origin, galley, palette.text);
                false
            } else {
                let response = ui.put(
                    field,
                    egui::TextEdit::singleline(&mut composer.prompt)
                        .id(Id::unique("newtab_widget_prompt"))
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO)
                        .align(egui::Align2::LEFT_CENTER)
                        .min_size(field.size())
                        .font(egui::TextStyle::Body)
                        .text_color(palette.text)
                        .hint_text(tr("newtab-composer-placeholder"))
                        .desired_width(field.width())
                        .char_limit(PROMPT_LIMIT)
                        .interactive(!busy),
                );
                if !busy && std::mem::take(&mut composer.focus_prompt) {
                    response.request_focus();
                }
                if response.changed() {
                    composer.preview = None;
                    composer.issue = None;
                }
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter))
            };
            let enabled = !busy && !composer.prompt.trim().is_empty();
            let label = tr(if composer.preview.is_some() {
                "newtab-composer-add"
            } else {
                "newtab-composer-generate"
            });
            let submit_action = if composer.preview.is_some() {
                UiAction::SaveCustomWidget
            } else {
                UiAction::GenerateWidget
            };
            let ink = if enabled {
                palette.text
            } else {
                palette.text_muted
            };
            if enabled {
                ui.painter().rect_filled(
                    submit,
                    palette.rounding(Tier::Pill, submit),
                    theme::mix(
                        palette.surface,
                        palette.accent,
                        if palette.dark { 0.34 } else { 0.18 },
                    ),
                );
            }
            if enabled
                && (button(ui, submit, "widget_composer_submit", label, palette)
                    .on_hover_text(label)
                    .clicked()
                    || enter)
            {
                actions.push(submit_action);
            }
            if submit_width > 55.0 {
                centered_text(ui, submit, label, 13.0, ink);
            } else {
                draw_icon(ui, submit.center(), Icon::Forward, ink);
            }
        }
    }
    surface.finish(ui, rect, Role::SearchPill);

    if progress < 0.95 || !open {
        return;
    }
    let status = if let Some(issue) = composer.issue {
        Some(tr(issue))
    } else if composer.loading_photo {
        Some(tr("newtab-widget-fetching-photo"))
    } else if composer.generation {
        Some(tr("newtab-composer-creating"))
    } else {
        composer.dictation.map(|phase| {
            tr(match phase {
                Dictation::Starting => "newtab-dictation-starting",
                Dictation::Listening => "newtab-dictation-listening",
                Dictation::Finishing => "newtab-dictation-finishing",
            })
        })
    };
    if let Some(preview) = composer.preview.as_mut() {
        let max_height = (content.height() * 0.38).clamp(88.0, 280.0);
        let grid_width = dashboard_width(content.width());
        let columns = columns_for_width(grid_width);
        let preview_span = preview.span.fit(columns, widgets::MAX_HEIGHT);
        let stride = (grid_width + GAP) / f32::from(columns);
        let panel_width = (stride * f32::from(preview_span.w) + 14.0)
            .max(286.0)
            .min(rect.width());
        let size_key = Id::unique((
            "newtab_widget_preview_height",
            &preview.title,
            preview.span.w,
            preview.span.h,
        ));
        let cached_height = ui.ctx().data(|data| data.get_temp::<f32>(size_key));
        let height = cached_height.unwrap_or(max_height).clamp(88.0, max_height);
        let bounds = Rect::from_min_size(
            pos2(
                rect.center().x - panel_width / 2.0,
                rect.top() - height - 10.0,
            ),
            vec2(panel_width, height),
        );
        ui.interact(
            bounds,
            Id::unique("newtab_widget_preview_surface"),
            Sense::click(),
        );
        let surface = glass_surface(ui, bounds, palette, Role::DashboardCard);
        let mut body = ui.new_child(
            UiBuilder::new()
                .id_salt("newtab_widget_preview")
                .max_rect(bounds.shrink(15.0)),
        );
        body.visuals_mut().override_text_color = Some(palette.text);
        body.horizontal_wrapped(|ui| {
            ui.strong(&preview.title);
            let summary = format!("{} × {}", preview.span.w, preview.span.h);
            egui::ComboBox::from_id_salt("newtab_preview_widget_size")
                .selected_text(if preview.automatic {
                    format!("{} · {summary}", tr("newtab-widget-fit-content"))
                } else {
                    summary
                })
                .show_glass(ui, |ui| {
                    if ui
                        .selectable_label(preview.automatic, tr("newtab-widget-fit-content"))
                        .clicked()
                    {
                        preview.automatic = true;
                        preview.span = custom::preferred_span(&preview.title, &preview.blocks);
                    }
                    for (span, label) in widgets::SIZES {
                        if ui
                            .selectable_label(!preview.automatic && span == preview.span, tr(label))
                            .clicked()
                        {
                            preview.span = span;
                            preview.automatic = false;
                        }
                    }
                });
        });
        if let Some(issue) = composer.issue {
            body.small(egui::RichText::new(tr(issue)).color(palette.text_muted));
        }
        body.add_space(6.0);
        let scroll = egui::ScrollArea::vertical()
            .max_height(body.available_height())
            .show(&mut body, |ui| {
                custom_widget_controls(
                    ui,
                    palette,
                    &mut preview.blocks,
                    jiff::Timestamp::now().as_second(),
                    (f32::from(preview_span.h) * stride - 84.0)
                        .clamp(46.0, (max_height - 80.0).max(46.0)),
                    None,
                );
            });
        let wanted = (scroll.inner_rect.top() - bounds.top() + scroll.content_size.y + 15.0)
            .clamp(88.0, max_height)
            .ceil();
        if (height - wanted).abs() >= 1.0 {
            ui.ctx().data_mut(|data| data.insert_temp(size_key, wanted));
            ui.ctx().request_repaint();
        }
        surface.finish(ui, bounds, Role::DashboardCard);
    } else if let Some(status) = status {
        let bounds = Rect::from_min_size(
            pos2(rect.left(), rect.top() - 43.0),
            vec2(rect.width(), 34.0),
        );
        let surface = glass_surface(ui, bounds, palette, Role::SearchPill);
        centered_text(ui, bounds.shrink(8.0), status, 12.0, palette.text);
        surface.finish(ui, bounds, Role::SearchPill);
    }
}

/// One of the backgrounds, and what it needs to be drawn.
pub(crate) struct Background<'a> {
    pub choice: NewTabBackground,
    /// Of the scene, for a background that is one; how much is there, for all.
    pub look: Look,
    pub moment: Moment,
    pub glow: &'a crate::dot_grid::Glow,
    pub motion: bool,
}

impl Background<'_> {
    pub fn paint(
        &self,
        ui: &Ui,
        painter: &egui::Painter,
        page: Rect,
        corners: egui::CornerRadius,
        chrome: &ChromeContext,
        palette: &Palette,
    ) {
        if self.choice.scene().is_some() {
            scene::paint(painter, page, corners, self.look, self.moment);
            return;
        }
        let mut painter = painter.clone();
        painter.multiply_opacity(self.look.there);
        if self.choice.animated() || self.choice == NewTabBackground::CustomImage {
            let animation = self
                .choice
                .animated()
                .then(|| crate::newtab_wallpaper::phase(ui, self.motion));
            crate::newtab_wallpaper::paint(
                &painter,
                page,
                corners,
                self.choice,
                palette,
                chrome.wallpaper.photo().as_ref(),
                animation,
            );
        } else if !chrome.native_glass.new_tab_backdrop {
            painter.rect_filled(page, corners, theme::page_base(palette));
        }
        if self.choice == NewTabBackground::Grid {
            crate::dot_grid::paint(
                &painter,
                page,
                corners,
                palette,
                palette.accent_ink(),
                self.glow,
            );
        }
    }
}

fn backdrop(
    ui: &Ui,
    chrome: &ChromeContext,
    page: Rect,
    content: Rect,
    palette: &Palette,
    background: NewTabBackground,
    stage: &Stage,
) {
    let painter = ui
        .ctx()
        .layer_painter(egui::LayerId::background())
        .with_clip_rect(page);
    // The native window already clips a full-bleed page. Inset pages share
    // the rounded path used by the content outline.
    let corners = if crate::ui::new_tab_fills_native_window(ui, page) {
        egui::CornerRadius::ZERO
    } else {
        theme::content_corners(palette)
    };

    let motion_enabled =
        chrome.settings.new_tab_animate_background && palette.material.animation > 0.0;
    let glow_id = ui.scope_id().with("new_tab_grid_glow");
    let lit = background == NewTabBackground::Grid && motion_enabled;
    let glow = crate::dot_grid::Glow::sample(ui, glow_id, content, lit);
    if motion_enabled && (lit || background.scene().is_some()) {
        // Registered before anything on the page, so only a click on the
        // page's empty space reaches it: that sends a ring out from there.
        let click = ui.interact(content, glow_id.with("click"), egui::Sense::click());
        if click.clicked()
            && let Some(at) = click.interact_pointer_pos()
        {
            if lit {
                crate::dot_grid::Glow::ripple(ui, glow_id, at);
            } else {
                scene::ripple(ui, scene_id(), at - page.min);
            }
        }
    }
    Background {
        choice: background,
        look: stage.look,
        moment: stage.moment,
        glow: &glow,
        motion: motion_enabled,
    }
    .paint(ui, &painter, page, corners, chrome, palette);
    if let Some(capture) = &chrome.capture {
        crate::backdrop::capture_into(&painter, page, capture);
    }
}

fn header(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    width: f32,
    has_wallpaper: bool,
    stage: &Stage,
    actions: &mut Vec<UiAction>,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, HEADER), Sense::hover());
    let ui = &mut ui.new_child(UiBuilder::new().id_salt("newtab_header").max_rect(rect));
    ui.multiply_opacity(stage.moment.enter(0.0, 0.9));
    if !stage.land {
        let badge = Rect::from_center_size(rect.left_center() + vec2(19.0, 0.0), vec2(38.0, 38.0));
        crate::ui::paint_application_icon(ui, badge, palette.dark);
    }
    let settings = Rect::from_center_size(rect.right_center() - vec2(19.0, 0.0), vec2(38.0, 38.0));
    let label = tr("newtab-customize-page");
    let round = palette.rounding(Tier::Pill, settings);
    inset(ui.painter(), settings, round, palette, 0.0);
    let response = button(ui, settings, "newtab_settings", label, palette).on_hover_text(label);
    stage.light.over(ui.painter(), settings, round, 0.0);
    let name = rect.shrink2(vec2(46.0, 0.0));
    let draw_labels = |offset, ink| {
        if !stage.land {
            text(ui, name.translate(offset), heion_core::APP_NAME, 20.0, ink);
        }
        draw_icon(ui, settings.center() + offset, Icon::Sliders, ink);
    };
    let ink = if has_wallpaper {
        // These two sit directly on the wallpaper. Outline the foreground
        // so it reads over both bright and dark parts of an image.
        let outline = palette.ink_on(Color32::WHITE).0;
        for offset in [
            vec2(-1.0, 0.0),
            vec2(1.0, 0.0),
            vec2(0.0, -1.0),
            vec2(0.0, 1.0),
        ] {
            draw_labels(offset, outline);
        }
        palette.ink_on(Color32::BLACK).0
    } else {
        palette.text
    };
    draw_labels(egui::Vec2::ZERO, ink);

    let popup = egui::Popup::menu(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(6.0)
        .width((width - 20.0).min(346.0));
    let max_height = (ui.ctx().content_rect().height() - 106.0).max(140.0);
    if !popup.is_open() && chrome.wallpaper.draft().is_some() {
        // The menu was closed on a picture that was still being changed.
        actions.push(UiAction::Backdrop(crate::pictures::Change::Cancel));
    }
    overlay_glass::popup(popup, ui.ctx(), |ui| {
        // The room on the right is inside what scrolls, for its bar to be in.
        let around = egui::Margin {
            right: 0,
            ..egui::Margin::same(8)
        };
        let gutter = egui::Margin {
            right: 8,
            ..egui::Margin::ZERO
        };
        egui::Frame::new().inner_margin(around).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(max_height)
                // A new menu is first laid out in less room than the window has.
                .min_scrolled_height(max_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    egui::Frame::new().inner_margin(gutter).show(ui, |ui| {
                        wallpaper_settings(ui, chrome, palette, label, actions);
                    });
                });
        });
    });
}

fn wallpaper_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    label: &str,
    actions: &mut Vec<UiAction>,
) {
    ui.label(egui::RichText::new(label).strong().color(palette.text));
    ui.add_space(4.0);
    crate::ui::backdrops::gallery(ui, chrome, palette, actions);
    ui.add_space(4.0);
    ui.separator();
    let motion_changed = crate::widgets::toggle(
        ui,
        &mut chrome.settings.new_tab_animate_background,
        tr("newtab-wallpaper-animate"),
        palette,
    );
    let widgets_changed = crate::widgets::toggle(
        ui,
        &mut chrome.settings.new_tab_show_widgets,
        tr("newtab-customize-widgets"),
        palette,
    );
    if widgets_changed && !chrome.settings.new_tab_show_widgets {
        ui.ctx().data_mut(|data| data.remove::<bool>(editing_id()));
    }
    ui.add_space(4.0);
    let edit = tr("newtab-edit-widgets");
    if crate::widgets::label_button(ui, palette, edit, 28.0, 22.0, false).clicked() {
        chrome.settings.new_tab_show_widgets = true;
        ui.ctx()
            .data_mut(|data| data.insert_temp(editing_id(), true));
        actions.push(UiAction::PersistSettings);
        ui.close();
    }
    if motion_changed || widgets_changed {
        actions.push(UiAction::PersistSettings);
        ui.ctx().request_repaint();
    }
}

/// `background` as a small picture of itself.
pub(crate) fn paint_thumbnail(
    painter: &egui::Painter,
    rect: Rect,
    radius: egui::CornerRadius,
    palette: &Palette,
    background: NewTabBackground,
    photo: Option<&crate::pictures::Photo>,
) {
    if let Some(scene) = background.scene() {
        let rim = rect.height() * 0.62;
        let look = Look::new(scene, palette.dark, palette.accent, FOLLOW, rim);
        scene::picture(painter, rect, radius, look);
    } else if background.animated() || background == NewTabBackground::CustomImage {
        crate::newtab_wallpaper::paint(painter, rect, radius, background, palette, photo, None);
    } else if background == NewTabBackground::Grid {
        const SPACING: f32 = 11.0;
        painter.rect_filled(rect, radius, theme::page_base(palette));
        let count = (rect.size() / SPACING).floor();
        let first = rect.center() - (count - vec2(1.0, 1.0)) * SPACING * 0.5;
        for column in 0..count.x as usize {
            for row in 0..count.y as usize {
                painter.circle_filled(
                    first + vec2(column as f32, row as f32) * SPACING,
                    0.75,
                    palette.accent_ink().gamma_multiply(0.5),
                );
            }
        }
    } else {
        crate::newtab_wallpaper::paint_glass(painter, rect, radius, background, palette);
    }
}

fn search(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    slot: Rect,
    stage: &Stage,
    actions: &mut Vec<UiAction>,
) {
    let entered = stage.moment.enter(0.6, 1.1);
    let full = slot.width().min(if stage.land { 600.0 } else { 660.0 });
    // It opens from its middle, and from its start where it is set from one.
    let width = full * (0.84 + 0.16 * entered);
    let bounds = if stage.wave {
        Rect::from_min_size(slot.min, vec2(width, slot.height()))
    } else {
        Rect::from_center_size(slot.center(), vec2(width, slot.height()))
    };
    if chrome
        .browser
        .command_bar
        .as_ref()
        .is_some_and(crate::ui::CommandBar::opened_from_home)
        || !ui.is_rect_visible(bounds)
        || entered <= 0.02
    {
        return;
    }

    let round = palette.rounding(Tier::Hero, bounds);
    let light = stage.light.on(entered);
    light.under(ui.painter(), bounds, round, 0.0);
    let surface = glass_surface_at(ui, bounds, palette, Role::SearchPill, entered);
    let ui = &mut ui.new_child(UiBuilder::new().id_salt("newtab_field").max_rect(bounds));
    if !surface.is_native() {
        ui.multiply_opacity(entered);
    }
    light.fill(ui.painter(), bounds, round);
    let engine = chrome.settings.search_engine;
    let compact = bounds.width() < 300.0;
    let chip_width = if compact { 51.0 } else { 140.0 };
    let chip = Rect::from_min_size(bounds.min + vec2(7.0, 7.0), vec2(chip_width, 40.0));
    ui.painter().rect(
        chip,
        palette.rounding(Tier::Pill, chip),
        palette
            .accent
            .gamma_multiply(if palette.dark { 0.20 } else { 0.14 }),
        Stroke::new(1.0, palette.accent.gamma_multiply(0.38)),
        StrokeKind::Inside,
    );
    let engine_label = format!("{}: {}", tr("settings-search-engine"), engine.label());
    let picker = button(ui, chip, "newtab_engine_picker", &engine_label, palette)
        .on_hover_text(&engine_label);
    engines::paint(
        ui.painter(),
        Rect::from_center_size(chip.left_center() + vec2(18.0, 0.0), vec2(17.0, 17.0)),
        engine,
        1.0,
    );
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(chip.right_center() - vec2(13.0, 0.0), vec2(10.0, 10.0)),
        Icon::CaretDown,
        palette.text_muted,
    );
    if !compact {
        text(
            ui,
            chip.with_min_x(chip.left() + 34.0)
                .with_max_x(chip.right() - 23.0),
            engine.label(),
            13.0,
            palette.text,
        );
    }

    let hint = tr("chrome-search-or-enter-an-address");
    let input = bounds.with_min_x(chip.right() + 3.0).shrink(4.0);
    let response = button(ui, input, "newtab_search", hint, palette);
    let mut title = input
        .with_min_x(input.left() + 7.0)
        .with_max_x(input.right() - 13.0);
    if bounds.width() >= 330.0 {
        let (shortcut, badge_width) = if cfg!(target_os = "macos") {
            ("⌘L", 36.0)
        } else {
            ("Ctrl+L", 57.0)
        };
        let badge = Rect::from_center_size(
            pos2(input.right() - 12.0 - badge_width * 0.5, input.center().y),
            vec2(badge_width, 27.0),
        );
        inset(
            ui.painter(),
            badge,
            palette.rounding(Tier::Row, badge),
            palette,
            0.0,
        );
        ui.painter().text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            shortcut,
            FontId::proportional(12.0),
            palette.text_muted,
        );
        title.set_right(badge.left() - 11.0);
    }
    text(ui, title, hint, 15.0, palette.text);
    light.over(ui.painter(), bounds, round, 0.0);
    // Over a scene of light one goes round the field for as long as the scene
    // moves. Over the fjord, and anything that keeps still, it goes round once,
    // as the page opens, and then lets the page rest.
    let (turn, strength) = if stage.moment.time != Moment::STILL.time && !stage.land {
        (stage.moment.time / 6.0, 1.0)
    } else {
        let part = ((stage.moment.intro - 0.7) / (scene::OPENING - 0.7)).clamp(0.0, 1.0);
        (part - 0.4, (part * std::f32::consts::PI).sin())
    };
    let strength = strength * if palette.dark { 0.95 } else { 0.8 } * entered;
    light.travelling(ui.painter(), bounds, round, turn, strength);
    surface.finish(ui, bounds, Role::SearchPill);

    if response.clicked() {
        actions.push(UiAction::OpenCommandFrom(bounds));
    }
    let picked = overlay_glass::popup(
        egui::Popup::menu(&picker).gap(4.0).width(168.0),
        ui.ctx(),
        |ui| {
            let mut picked = None;
            for option in SearchEngine::ALL {
                if ui
                    .selectable_label(engine == option, engines::named(ui.ctx(), option))
                    .clicked()
                {
                    picked = Some(option);
                    ui.close();
                }
            }
            picked
        },
    );
    if let Some(option) = picked.and_then(|popup| popup.inner)
        && option != engine
    {
        chrome.settings.search_engine = option;
        actions.push(UiAction::PersistSettings);
        ui.ctx().request_repaint();
    }
}

fn cards(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    width: f32,
    stage: &Stage,
    actions: &mut Vec<UiAction>,
) {
    let columns = stage.columns;
    let mut placed = widgets::arrange(&custom::tiles(chrome.settings), columns);
    let editing = ui.ctx().data(|data| data.get_temp::<bool>(editing_id())) == Some(true);
    if editing {
        ui.horizontal_wrapped(|ui| {
            let add = ui.press(tr("newtab-add-card"));
            overlay_glass::popup(egui::Popup::menu(&add), ui.ctx(), |ui| {
                for kind in Kind::ALL {
                    let available = placed.iter().all(|widget| widget.kind != kind);
                    let before = placed.clone();
                    if ui
                        .press_if(available, egui::Button::new(kind.label()))
                        .clicked()
                        && widgets::add(&mut placed, kind, columns)
                    {
                        save_widgets(chrome, &before, &placed, actions);
                        ui.close();
                    }
                }
            });
            if ui.press(tr("common-done")).clicked() {
                ui.ctx().data_mut(|data| data.remove::<bool>(editing_id()));
            }
        });
        ui.add_space(8.0);
    }
    if placed.is_empty() && !editing {
        return;
    }
    let occupied = placed
        .iter()
        .map(|widget| widget.cell.row + widget.span.h)
        .max()
        .unwrap_or(0);
    let active_drag = ui.ctx().dragged_id().or_else(|| ui.ctx().drag_stopped_id());
    let rows = if editing
        || placed
            .iter()
            .any(|widget| is_edit_handle(ui, widget.kind, active_drag))
    {
        (occupied + widgets::MAX_HEIGHT).min(widgets::ROWS)
    } else {
        occupied
    };
    let cell = (width - GAP * f32::from(columns - 1)) / f32::from(columns);
    let height = cell * f32::from(rows) + GAP * f32::from(rows.saturating_sub(1));
    let (board, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    // On a board of fewer columns than the cards were placed for, they can
    // end up to one side of it. Bring them back to the middle.
    let still = active_drag.is_none() && !editing;
    let settled = |name: &str, value: f32| {
        ui.ctx().animate_value_with_time(
            Id::unique("newtab_board").with(name),
            value,
            0.22 * palette.material.animation.min(1.0),
        )
    };
    let used = placed
        .iter()
        .map(|widget| widget.cell.col + widget.span.w)
        .max()
        .unwrap_or(columns);
    let aside = if still && columns < widgets::COLUMNS {
        f32::from(columns - used) * (cell + GAP) * 0.5
    } else {
        0.0
    };
    let board = board.translate(vec2(settled("aside", aside), 0.0));
    let stands = settled("stands", if still { 1.0 } else { 0.0 });
    let base = Metrics {
        rows,
        ..Metrics::new(board, columns, cell, GAP)
    };
    let lean = stage.moment.lean(stage.page);
    let scale = ui.ctx().pixels_per_point();
    let snap = |points: f32| (points * scale).round() / scale;
    let mut change = None;
    let reveal = ui.ctx().data(|data| data.get_temp::<u64>(reveal_id()));
    for (index, widget) in placed.iter().enumerate() {
        let place = base.rect(widget.cell, widget.span);
        // Nearer cards lean further, so the group has some depth to it.
        let depth = match stage.stand {
            Stand::Level => 0.0,
            Stand::Curve => 5.0,
            Stand::Stagger => 10.0 + 4.0 * ((index * 5) % 4) as f32,
        };
        let entered = stage.moment.enter(0.85 + 0.13 * index.min(8) as f32, 1.1);
        let stood = stage.stand.offset(place, board.center().x, stage.page);
        let offset = vec2(
            snap(-lean.x * depth * stands),
            snap((stood - lean.y * depth) * stands + 34.0 * (1.0 - entered)),
        );
        let grid = Metrics {
            origin: base.origin + offset,
            ..base
        };
        let rect = place.translate(offset);
        if entered <= 0.02 {
            continue;
        }
        if let Kind::Custom(id) = widget.kind
            && Some(id) == reveal
        {
            ui.scroll_to_rect(rect, Some(egui::Align::Center));
            ui.ctx().data_mut(|data| data.remove::<u64>(reveal_id()));
        }
        let dragging = is_edit_handle(ui, widget.kind, active_drag);
        if !ui.is_rect_visible(rect) && !dragging {
            continue;
        }
        let control = widget.span.h == 1;
        let role = if control {
            Role::DashboardControl
        } else {
            Role::DashboardCard
        };
        let round = f32::from(role.radius()).min(rect.size().min_elem() * 0.5);
        let light = stage.light.on(entered);
        light.under(ui.painter(), rect, round, 0.0);
        let surface = glass_surface_at(ui, rect, palette, role, entered);
        let ink = if surface.is_native() { 1.0 } else { entered };
        light.fill(ui.painter(), rect, round);
        let compact = control || rect.width() < 126.0 || rect.height() < 108.0;
        let options_open = egui::Popup::is_id_open(ui.ctx(), widget_options_id(ui, widget.kind));
        let edit_controls = (editing || dragging || options_open || ui.rect_contains_pointer(rect))
            .then(|| CardEditControls::new(rect, compact));
        let body_rect = edit_controls.map_or(rect, |controls| controls.content);
        let mut card = ui.new_child(
            UiBuilder::new()
                .id_salt(("newtab_card", widget.kind))
                .max_rect(body_rect),
        );
        card.set_clip_rect(ui.clip_rect().intersect(body_rect));
        card.multiply_opacity(ink);
        if editing {
            card.disable();
            card.set_opacity(ui.opacity() * ink);
        }
        let symbol_only = edit_controls.is_some_and(|controls| controls.symbol_only);
        if let Kind::Custom(id) = widget.kind {
            if let Some(custom) = chrome
                .settings
                .new_tab_custom_widgets
                .iter_mut()
                .find(|item| item.id == id)
            {
                draw_custom_widget(
                    &mut card,
                    palette,
                    body_rect,
                    custom,
                    compact,
                    symbol_only,
                    actions,
                );
            }
        } else if compact {
            compact_widget(
                &card,
                chrome,
                palette,
                body_rect,
                *widget,
                symbol_only,
                actions,
            );
        } else {
            let inner = rect.shrink(15.0);
            match widget.kind {
                Kind::Clock => clock(&card, palette, inner),
                Kind::Recent => recent(&card, chrome, palette, inner, actions),
                Kind::Pinned => pinned(&card, chrome, palette, inner, actions),
                Kind::Checklist => checklist(&mut card, chrome, palette, inner),
                Kind::Workspace => pulse(&card, chrome, palette, inner),
                Kind::Custom(_) => {},
            }
        }
        if let Some(controls) = edit_controls {
            let fit = if let Kind::Custom(id) = widget.kind {
                chrome
                    .settings
                    .new_tab_custom_widgets
                    .iter()
                    .find(|card| card.id == id)
                    .map(|card| custom::preferred_span(&card.title, &card.blocks))
            } else {
                widgets::defaults()
                    .iter()
                    .find(|item| item.kind == widget.kind)
                    .map(|item| item.span)
            };
            change = edit_widget(ui, palette, grid, &placed, index, controls, fit).or(change);
        }
        light.over(ui.painter(), rect, round, 0.0);
        surface.finish(ui, rect, role);
    }
    match change {
        Some(WidgetEdit::Commit(next)) => save_widgets(chrome, &placed, &next, actions),
        Some(WidgetEdit::Preview { widget, resizing }) => {
            paint_widget_preview(ui, palette, base, widget, resizing);
        },
        None => {},
    }
}

fn save_widgets(
    chrome: &mut ChromeContext,
    before: &[Widget],
    after: &[Widget],
    actions: &mut Vec<UiAction>,
) {
    let updated = widgets::apply_view_edit(&custom::tiles(chrome.settings), before, after);
    custom::save_layout(chrome.settings, &updated);
    actions.push(UiAction::PersistSettings);
}

fn draw_custom_widget(
    ui: &mut Ui,
    palette: &Palette,
    rect: Rect,
    card: &mut CustomWidget,
    compact: bool,
    symbol_only: bool,
    actions: &mut Vec<UiAction>,
) {
    let timestamp = jiff::Timestamp::now();
    let now = timestamp.as_second();
    let repaint = if card
        .blocks
        .iter()
        .any(|block| matches!(block, Block::Timer { ends_at: Some(end), .. } if *end > now))
    {
        Some(1)
    } else if card
        .blocks
        .iter()
        .any(|block| matches!(block, Block::Date { .. } | Block::Clock { .. }))
    {
        Some(60 - now.rem_euclid(60))
    } else {
        None
    };
    if let Some(seconds) = repaint {
        ui.ctx()
            .request_repaint_after(Duration::from_secs(seconds as u64));
    }
    let glyph = match card.blocks.first() {
        Some(Block::Checklist(_)) => Icon::Todo,
        Some(Block::Timer { .. } | Block::Clock { .. }) => Icon::Clock,
        Some(Block::Links(_)) => Icon::Globe,
        Some(Block::Image(_)) => Icon::Image,
        Some(Block::Counter { .. } | Block::Metric { .. }) => Icon::TrendUp,
        Some(Block::Date { .. }) => Icon::Calendar,
        _ => Icon::Note,
    };
    if symbol_only {
        if rect.height() >= 12.0 {
            icons::draw_icon(
                ui.painter(),
                Rect::from_center_size(rect.center(), vec2(14.0, 14.0)),
                glyph,
                palette.accent_ink(),
            );
        }
        return;
    }
    if compact {
        let title = match card.blocks.as_slice() {
            [
                Block::Timer {
                    minutes, ends_at, ..
                },
            ] => timer_text(*minutes, *ends_at, now),
            [Block::Counter { value, .. }] => format!("{} · {value}", card.title),
            [Block::Clock { zone, .. }] => {
                custom::clock_time(zone, timestamp).unwrap_or_else(|| card.title.clone())
            },
            _ => card.title.clone(),
        };
        let response = card_button(ui, rect, ("custom_widget", card.id), &card.title, palette)
            .on_hover_text(&card.title);
        centered_text(ui, rect.shrink2(vec2(5.0, 0.0)), &title, 12.0, palette.text);
        overlay_glass::popup(egui::Popup::menu(&response).width(260.0), ui.ctx(), |ui| {
            ui.strong(&card.title);
            egui::ScrollArea::vertical()
                .max_height(285.0)
                .show(ui, |ui| {
                    custom_widget_controls(
                        ui,
                        palette,
                        &mut card.blocks,
                        now,
                        220.0,
                        Some(actions),
                    );
                });
        });
        return;
    }
    let inner = rect.shrink(15.0);
    heading(ui, inner, palette, glyph, &card.title);
    let body = inner.with_min_y(inner.top() + 27.0);
    let mut body_ui = ui.new_child(UiBuilder::new().id_salt("widget_body").max_rect(body));
    egui::ScrollArea::vertical()
        .max_height(body.height())
        .auto_shrink([false; 2])
        .show(&mut body_ui, |ui| {
            custom_widget_controls(
                ui,
                palette,
                &mut card.blocks,
                now,
                (body.height() - 24.0).max(30.0),
                Some(actions),
            );
        });
}

fn timer_text(minutes: u16, ends_at: Option<i64>, now: i64) -> String {
    let seconds = ends_at.map_or(i64::from(minutes) * 60, |end| {
        end.saturating_sub(now).max(0)
    });
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn custom_widget_controls(
    ui: &mut Ui,
    palette: &Palette,
    blocks: &mut [Block],
    now: i64,
    image_height: f32,
    mut actions: Option<&mut Vec<UiAction>>,
) {
    ui.visuals_mut().override_text_color = Some(palette.text);
    let single = blocks.len() == 1;
    for (index, block) in blocks.iter_mut().enumerate() {
        if index > 0 {
            ui.add_space(5.0);
        }
        ui.push_id(index, |ui| {
            let interactive = actions.is_some();
            let mut changed = false;
            match block {
                Block::Image(photo) => {
                    let height = if single {
                        image_height
                    } else {
                        image_height.min(160.0)
                    };
                    draw_widget_photo(ui, photo, height, actions.as_deref_mut());
                },
                Block::Text(text) => {
                    ui.label(text.as_str());
                },
                Block::Bullets(rows) => {
                    for row in rows {
                        ui.label(format!("• {row}"));
                    }
                },
                Block::Checklist(items) => {
                    for item in items {
                        changed |= ui
                            .add_enabled(
                                interactive,
                                egui::Checkbox::new(&mut item.done, &item.text),
                            )
                            .changed();
                    }
                },
                Block::Note { label, text } => {
                    ui.strong(label.as_str());
                    if interactive {
                        let place =
                            Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 46.0));
                        changed = line_edit(
                            ui,
                            place,
                            palette,
                            egui::TextEdit::multiline(text)
                                .desired_rows(2)
                                .desired_width(place.width())
                                .hint_text(tr("newtab-write-note")),
                            0,
                        )
                        .changed();
                        if changed {
                            Block::limit_note(text);
                        }
                    } else {
                        ui.label(if text.is_empty() {
                            tr("newtab-write-note")
                        } else {
                            text.as_str()
                        });
                    }
                },
                Block::Links(links) => {
                    for link in links {
                        if interactive {
                            if ui.link(&link.label).on_hover_text(&link.url).clicked()
                                && let Some(actions) = actions.as_deref_mut()
                            {
                                actions.push(UiAction::Navigate(link.url.clone()));
                            }
                        } else {
                            ui.label(egui::RichText::new(&link.label).color(palette.accent_ink()))
                                .on_hover_text(&link.url);
                        }
                    }
                },
                Block::Metric { label, text } => {
                    ui.strong(label.as_str());
                    ui.label(egui::RichText::new(text.as_str()).size(20.0));
                },
                Block::Counter {
                    label,
                    value,
                    goal,
                    step,
                } => {
                    ui.strong(label.as_str());
                    ui.horizontal_wrapped(|ui| {
                        let (limit, delta) = (custom::COUNTER_LIMIT, *step);
                        if ui
                            .press_if(interactive && *value > -limit, egui::Button::new("−"))
                            .on_hover_text(tr("newtab-decrease-counter"))
                            .clicked()
                        {
                            *value = (*value - delta).max(-limit);
                            changed = true;
                        }
                        ui.label(
                            egui::RichText::new(value.to_string())
                                .monospace()
                                .size(17.0),
                        );
                        if ui
                            .press_if(interactive && *value < limit, egui::Button::new("+"))
                            .on_hover_text(tr("newtab-increase-counter"))
                            .clicked()
                        {
                            *value = (*value + delta).min(limit);
                            changed = true;
                        }
                    });
                    if let Some(goal) = *goal {
                        ui.add(
                            egui::ProgressBar::new((*value as f32 / goal as f32).clamp(0.0, 1.0))
                                .fill(palette.accent)
                                .text(format!("{value} / {goal}")),
                        );
                    }
                },
                Block::Timer {
                    label,
                    minutes,
                    ends_at,
                } => {
                    if !label.is_empty() {
                        ui.strong(label.as_str());
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(timer_text(*minutes, *ends_at, now)).size(22.0),
                        );
                        if interactive
                            && ends_at.is_none_or(|end| end <= now)
                            && ui.press(tr("newtab-start-countdown")).clicked()
                        {
                            *ends_at = Some(now + i64::from(*minutes) * 60);
                            changed = true;
                        }
                        if interactive
                            && ends_at.is_some()
                            && ui.press(tr("newtab-reset-countdown")).clicked()
                        {
                            *ends_at = None;
                            changed = true;
                        }
                    });
                },
                Block::Date { label, date } => {
                    if !label.is_empty() {
                        ui.strong(label.as_str());
                    }
                    let today = jiff::ZonedDateTime::now().date();
                    if let Some(days) = date
                        .parse::<jiff::civil::Date>()
                        .ok()
                        .and_then(|day| today.until(day).ok())
                        .map(|span| span.get_days())
                    {
                        let text = if days < 0 {
                            tr("newtab-date-passed").to_owned()
                        } else if days == 0 {
                            tr("newtab-date-today").to_owned()
                        } else {
                            crate::l10n::message("newtab-days-left", [("days", days.into())])
                        };
                        ui.label(text);
                    }
                    ui.small(date.as_str());
                },
                Block::Clock { label, zone } => {
                    if !label.is_empty() {
                        ui.strong(label.as_str());
                    }
                    if let Some(time) = custom::clock_time(zone, jiff::Timestamp::now()) {
                        ui.label(egui::RichText::new(time).size(22.0));
                    } else {
                        ui.label(tr("newtab-widget-zone-unavailable"));
                    }
                },
            }
            if changed && let Some(actions) = actions.as_deref_mut() {
                actions.push(UiAction::PersistSettings);
            }
        });
    }
}

fn draw_widget_photo(
    ui: &mut Ui,
    photo: &crate::widget_photo::Photo,
    max_height: f32,
    actions: Option<&mut Vec<UiAction>>,
) {
    let Some((asset, texture)) = photo
        .asset
        .as_ref()
        .and_then(|asset| Some((asset, asset.texture(ui.ctx())?)))
    else {
        ui.label(tr("newtab-widget-photo-unavailable"));
        return;
    };
    let size = texture.resolution_vec2();
    let scale = (ui.available_width() / size.x)
        .min(max_height / size.y)
        .max(0.01);
    let size = size * scale;
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y), Sense::hover());
    let rect = Rect::from_center_size(line.center(), size);
    ui.painter().add(
        egui::epaint::RectShape::filled(rect, 9, Color32::WHITE)
            .with_texture(texture.id(), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))),
    );
    let description = if photo.title.is_empty() {
        tr("newtab-widget-photo")
    } else {
        &photo.title
    };
    ui.interact(rect, ui.scope_id().with("photo"), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, description));
    if let Some(actions) = actions {
        if ui
            .link(egui::RichText::new(&asset.credit).small())
            .on_hover_text(&asset.source_page)
            .clicked()
        {
            actions.push(UiAction::Navigate(asset.source_page.clone()));
        }
    } else {
        ui.small(&asset.credit);
    }
}

fn move_handle_id(ui: &Ui, kind: Kind) -> Id {
    ui.scope_id().with(("move_widget", kind))
}

fn resize_handle_id(ui: &Ui, kind: Kind) -> Id {
    ui.scope_id().with(("resize_widget", kind))
}

fn widget_options_id(ui: &Ui, kind: Kind) -> Id {
    move_handle_id(ui, kind).with("options")
}

fn is_edit_handle(ui: &Ui, kind: Kind, active: Option<Id>) -> bool {
    active.is_some_and(|id| id == move_handle_id(ui, kind) || id == resize_handle_id(ui, kind))
}

#[derive(Clone, Copy)]
struct CardEditControls {
    grip: Rect,
    remove: Rect,
    resize: Rect,
    content: Rect,
    symbol_only: bool,
}

impl CardEditControls {
    fn new(rect: Rect, compact: bool) -> Self {
        let hit = (rect.size().min_elem() * 0.5).clamp(16.0, 22.0);
        let half = hit / 2.0;
        let box_at = |x, y| Rect::from_center_size(pos2(x, y), vec2(hit, hit));
        if compact && rect.width() >= 112.0 {
            // On a pill the actions share its center line and the content
            // stops before the controls, clear of the rounded cap.
            let y = rect.center().y;
            let x = rect.right() - half - 9.0;
            let spacing = hit + 3.0;
            let grip = box_at(x - 2.0 * spacing, y);
            let content = rect.with_max_x(grip.left() - 2.0);
            return Self {
                grip,
                remove: box_at(x, y),
                resize: box_at(x - spacing, y),
                symbol_only: content.width() < 82.0,
                content,
            };
        }
        if compact {
            let top = rect.top() + half + 4.0;
            let bottom = rect.bottom() - half - 4.0;
            let x = rect.center().x;
            let offset = (half + 2.0).min(rect.width() / 4.0);
            return Self {
                grip: box_at(x - offset, top),
                remove: box_at(x + offset, top),
                resize: box_at(x + offset, bottom),
                content: box_at(x - offset, bottom),
                symbol_only: true,
            };
        }
        let right = rect.right() - half - 8.0;
        let top = rect.top() + 25.0;
        Self {
            grip: box_at(right - hit - 4.0, top),
            remove: box_at(right, top),
            resize: box_at(right, rect.bottom() - half - 8.0),
            content: rect,
            symbol_only: false,
        }
    }
}

enum WidgetEdit {
    Commit(Vec<Widget>),
    Preview { widget: Widget, resizing: bool },
}

fn edit_widget(
    ui: &Ui,
    palette: &Palette,
    grid: Metrics,
    placed: &[Widget],
    index: usize,
    controls: CardEditControls,
    fit: Option<crate::grid::Span>,
) -> Option<WidgetEdit> {
    let widget = placed[index];
    let rect = grid.rect(widget.cell, widget.span);
    let remove = tr("newtab-take-this-card-off");
    let glyph = (controls.remove.width() - 6.0).min(15.0);
    let draw = |rect: Rect, icon| {
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(glyph, glyph)),
            icon,
            palette.text,
        );
    };
    let remove_response = button(
        ui,
        controls.remove,
        ("newtab_remove_widget", widget.kind),
        remove,
        palette,
    );
    draw(controls.remove, Icon::Close);
    if overlay_glass::tooltip(remove_response, palette, remove).clicked() {
        return Some(WidgetEdit::Commit(
            placed
                .iter()
                .copied()
                .filter(|other| other.kind != widget.kind)
                .collect(),
        ));
    }

    let move_label = tr("newtab-widget-options");
    let resize_label = tr("newtab-resize-widget");
    let drag = ui.interact(
        controls.grip,
        move_handle_id(ui, widget.kind),
        Sense::click_and_drag(),
    );
    drag.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, move_label));
    let corner = ui.interact(
        controls.resize,
        resize_handle_id(ui, widget.kind),
        Sense::drag(),
    );
    for response in [&drag, &corner] {
        if response.hovered() || response.is_pointer_button_down_on() {
            ui.painter().rect_filled(
                response.rect,
                palette.corner(Tier::Control),
                palette.surface_hover,
            );
        }
    }
    draw(controls.grip, Icon::DragHandle);
    draw(controls.resize, Icon::Resize);
    corner.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, resize_label));
    let drag = drag.on_hover_cursor(CursorIcon::Grab);
    let corner = corner.on_hover_cursor(CursorIcon::ResizeNwSe);
    if !egui::Popup::is_id_open(ui.ctx(), widget_options_id(ui, widget.kind)) {
        overlay_glass::tooltip(drag.clone(), palette, tr("newtab-drag-widget"));
        overlay_glass::tooltip(corner.clone(), palette, resize_label);
    }

    let mut change = None;
    overlay_glass::popup(
        egui::Popup::menu(&drag).id(widget_options_id(ui, widget.kind)),
        ui.ctx(),
        |ui| {
            for (label, col, row) in [
                ("newtab-move-left", -1, 0),
                ("newtab-move-right", 1, 0),
                ("newtab-move-up", 0, -1),
                ("newtab-move-down", 0, 1),
            ] {
                let candidate = Widget {
                    cell: Cell::new(
                        widget.cell.col.saturating_add_signed(col),
                        widget.cell.row.saturating_add_signed(row),
                    ),
                    ..widget
                };
                let next = widgets::reposition(placed, index, candidate, grid.columns, grid.rows);
                if ui
                    .press_if(next.is_some(), egui::Button::new(tr(label)))
                    .clicked()
                {
                    change = next.map(WidgetEdit::Commit);
                    ui.close();
                }
            }
            ui.separator();
            if let Some(span) = fit {
                let span = span.fit(grid.columns - widget.cell.col, grid.rows - widget.cell.row);
                let candidate = Widget { span, ..widget };
                let next = widgets::reposition(placed, index, candidate, grid.columns, grid.rows);
                if ui
                    .add_enabled(
                        next.is_some(),
                        egui::Button::new(tr("newtab-widget-fit-content")),
                    )
                    .clicked()
                {
                    change = next.map(WidgetEdit::Commit);
                    ui.close();
                }
            }
            for (span, label) in widgets::SIZES {
                let candidate = Widget { span, ..widget };
                let next = widgets::reposition(placed, index, candidate, grid.columns, grid.rows);
                if ui
                    .add_enabled(
                        next.is_some(),
                        egui::Button::new(tr(label)).selected(span == widget.span),
                    )
                    .clicked()
                {
                    change = next.map(WidgetEdit::Commit);
                    ui.close();
                }
            }
        },
    );
    for (response, resizing) in [(drag, false), (corner, true)] {
        let delta = if let Some(delta) = response.total_drag_delta() {
            ui.ctx()
                .data_mut(|data| data.insert_temp(response.id, delta));
            delta
        } else if response.drag_stopped() {
            ui.ctx()
                .data_mut(|data| data.remove_temp::<egui::Vec2>(response.id))
                .unwrap_or_default()
        } else {
            continue;
        };
        let mut candidate = widget;
        if resizing {
            let stride = grid.cell + egui::Vec2::splat(GAP);
            let steps = delta / stride;
            if steps.x.abs().max(steps.y.abs()) < 0.5 {
                continue;
            }
            let size = vec2(f32::from(widget.span.w), f32::from(widget.span.h)) + steps;
            let Some(span) = widgets::snap_size(
                size,
                grid.columns - widget.cell.col,
                grid.rows - widget.cell.row,
            ) else {
                continue;
            };
            candidate.span = span;
        } else {
            candidate.cell = grid.cell_at(rect.min + delta, widget.span);
        }
        if let Some(next) = widgets::reposition(placed, index, candidate, grid.columns, grid.rows) {
            change = if response.drag_stopped() {
                Some(WidgetEdit::Commit(next))
            } else {
                Some(WidgetEdit::Preview {
                    widget: candidate,
                    resizing,
                })
            };
        }
    }
    change
}

fn paint_widget_preview(ui: &Ui, palette: &Palette, grid: Metrics, widget: Widget, resizing: bool) {
    let outline = grid.rect(widget.cell, widget.span);
    if !ui.is_rect_visible(outline) {
        return;
    }
    // Capture after every card so the native glass compositor places this
    // ink above the old card, including when the target fits inside it.
    let preview = Surface::begin_page(ui, palette.translucency == Translucency::LiquidGlass);
    let role = if widget.span.h == 1 {
        Role::DashboardControl
    } else {
        Role::DashboardCard
    };
    let radius = role.radius().min((outline.size().min_elem() * 0.5) as u8);
    let painter = ui.painter();
    painter.rect_stroke(
        outline,
        radius,
        Stroke::new(4.0, palette.surface),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        outline,
        radius,
        Stroke::new(2.0, palette.accent),
        StrokeKind::Inside,
    );
    if resizing {
        let size = crate::l10n::message(
            "newtab-widget-grid-size",
            [
                ("columns", i32::from(widget.span.w).into()),
                ("rows", i32::from(widget.span.h).into()),
            ],
        );
        let center = outline.center_bottom() - vec2(0.0, 16.0);
        let chip = Rect::from_center_size(center, vec2(45.0_f32.min(outline.width() - 8.0), 20.0));
        painter.rect_filled(chip, palette.corner(Tier::Row), palette.surface);
        centered_text(ui, chip.shrink2(vec2(2.0, 0.0)), &size, 11.0, palette.text);
    }
    preview.finish(ui, outline, Role::DashboardDragPreview);
}

fn clock(ui: &Ui, palette: &Palette, rect: Rect) {
    let now = local_clock(ui);
    let date_top = rect.height() - 25.0;
    let time_height = date_top - 25.0;
    heading(ui, rect, palette, Icon::Clock, tr("newtab-clock"));
    text(
        ui,
        band(rect, 22.0, time_height),
        &now.strftime("%H:%M").to_string(),
        (time_height - 5.0).clamp(20.0, 55.0),
        palette.text,
    );
    text(
        ui,
        band(rect, date_top, 24.0),
        &calendar_date(&now),
        13.0,
        palette.text_muted,
    );
}

/// "Monday, 1 January", in the language Heion is showing.
pub(crate) fn calendar_date(date: &jiff::ZonedDateTime) -> String {
    const WEEKDAYS: [&str; 7] = [
        "clock-weekday-monday",
        "clock-weekday-tuesday",
        "clock-weekday-wednesday",
        "clock-weekday-thursday",
        "clock-weekday-friday",
        "clock-weekday-saturday",
        "clock-weekday-sunday",
    ];
    const MONTHS: [&str; 12] = [
        "clock-month-january",
        "clock-month-february",
        "clock-month-march",
        "clock-month-april",
        "clock-month-may",
        "clock-month-june",
        "clock-month-july",
        "clock-month-august",
        "clock-month-september",
        "clock-month-october",
        "clock-month-november",
        "clock-month-december",
    ];
    crate::l10n::message(
        "clock-date",
        [
            (
                "weekday",
                crate::l10n::text(WEEKDAYS[date.weekday().to_monday_zero_offset() as usize]).into(),
            ),
            ("day", date.day().into()),
            (
                "month",
                crate::l10n::text(MONTHS[(date.month() - 1) as usize]).into(),
            ),
        ],
    )
}

fn local_clock(ui: &Ui) -> jiff::ZonedDateTime {
    let now = jiff::ZonedDateTime::now();
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs((60 - now.second()) as u64));
    now
}

fn compact_widget(
    ui: &Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    rect: Rect,
    widget: Widget,
    symbol_only: bool,
    actions: &mut Vec<UiAction>,
) {
    let (glyph, value, icon, action) = match widget.kind {
        Kind::Clock => (
            Icon::Clock,
            local_clock(ui).strftime("%H:%M").to_string(),
            None,
            None,
        ),
        Kind::Recent => {
            let last = chrome.library.history.last();
            (
                Icon::Recent,
                last.map_or("", |visit| {
                    crate::ui::display_name(&visit.title, &visit.url)
                })
                .to_owned(),
                last.and_then(|visit| chrome.saved_favicons.get(ui.ctx(), &visit.url)),
                last.map(|visit| UiAction::Navigate(visit.url.clone())),
            )
        },
        Kind::Pinned => {
            let pin = chrome
                .browser
                .workspaces
                .iter()
                .flat_map(|space| &space.tabs)
                .find(|tab| tab.pinned);
            (
                Icon::Pin,
                pin.map_or("", |tab| crate::ui::display_name(&tab.title, &tab.url))
                    .to_owned(),
                pin.and_then(|tab| chrome.tab_icon(ui.ctx(), tab)),
                pin.map(|tab| UiAction::SelectTab(tab.id)),
            )
        },
        Kind::Checklist => (
            Icon::Todo,
            format!(
                "{}/{}",
                chrome.library.tasks.iter().filter(|task| task.done).count(),
                chrome.library.tasks.len()
            ),
            None,
            None,
        ),
        Kind::Workspace => (
            Icon::TrendUp,
            chrome
                .browser
                .workspaces
                .get(chrome.browser.active_workspace)
                .map_or("", |space| space.name.as_str())
                .to_owned(),
            None,
            None,
        ),
        Kind::Custom(_) => return,
    };
    if symbol_only {
        if rect.height() >= 12.0 {
            icons::draw_icon(
                ui.painter(),
                Rect::from_center_size(rect.center(), vec2(14.0, 14.0)),
                glyph,
                palette.accent_ink(),
            );
        }
        return;
    }
    let title = widget.kind.label();
    let label = if value.is_empty() {
        title.to_owned()
    } else {
        format!("{title} · {value}")
    };
    let checklist = widget.kind == Kind::Checklist;
    if action.is_some() || checklist {
        let response = card_button(ui, rect, ("newtab_compact", widget.kind), &label, palette)
            .on_hover_text(&label);
        if let Some(action) = action
            && response.clicked()
        {
            actions.push(action);
        }
        if checklist {
            overlay_glass::popup(egui::Popup::menu(&response).width(280.0), ui.ctx(), |ui| {
                let (bounds, _) = ui.allocate_exact_size(vec2(280.0, 148.0), Sense::hover());
                self::checklist(ui, chrome, palette, bounds);
            });
        }
    } else {
        ui.interact(rect, ui.scope_id().with("compact_summary"), Sense::hover())
            .on_hover_text(label);
    }
    let horizontal = rect.width() >= rect.height() * 1.5;
    let icon_at = if horizontal {
        rect.left_center() + vec2(20.0, 0.0)
    } else {
        rect.center_top() + vec2(0.0, rect.height() * 0.32)
    };
    if let Some(icon) = icon {
        icon.paint(
            ui.painter(),
            Rect::from_center_size(icon_at, vec2(19.0, 19.0)),
            palette.dark,
            1.0,
        );
    } else {
        draw_icon(ui, icon_at, glyph, palette.accent_ink());
    }
    if horizontal {
        let labels = rect
            .with_min_x(rect.left() + 35.0)
            .with_max_x(rect.right() - 9.0);
        if value.is_empty() {
            text(ui, labels, title, 12.5, palette.text);
        } else {
            let mid = labels.center().y;
            text(ui, labels.with_max_y(mid), title, 10.0, palette.text_muted);
            text(ui, labels.with_min_y(mid), &value, 13.0, palette.text);
        }
    } else {
        let label = if value.is_empty() { title } else { &value };
        let bounds = rect.shrink2(vec2(5.0, 0.0));
        centered_text(
            ui,
            band(bounds, rect.height() * 0.5, rect.height() * 0.34),
            label,
            12.0,
            palette.text,
        );
    }
}

fn recent(
    ui: &Ui,
    chrome: &ChromeContext,
    palette: &Palette,
    rect: Rect,
    actions: &mut Vec<UiAction>,
) {
    heading(ui, rect, palette, Icon::Recent, tr("newtab-recent"));
    let mut shown = std::collections::HashSet::with_capacity(3);
    let dense = rect.height() < 137.0;
    let (top, step) = if dense { (24.0, 23.0) } else { (35.0, 37.0) };
    for (index, visit) in chrome
        .library
        .history
        .iter()
        .rev()
        .filter(|visit| shown.insert(visit.url.as_str()))
        .take(((rect.height() - top) / step).floor().max(1.0) as usize)
        .enumerate()
    {
        let row = band(rect, top + index as f32 * step, step - 2.0);
        let title = crate::ui::display_name(&visit.title, &visit.url);
        if button(ui, row, ("newtab_visit", index), title, palette)
            .on_hover_text(title)
            .clicked()
        {
            actions.push(UiAction::Navigate(visit.url.clone()));
        }
        let icon_rect =
            Rect::from_center_size(row.left_center() + vec2(13.0, 0.0), vec2(15.0, 15.0));
        if !crate::ui::paint_site_icon(ui, chrome.saved_favicons, &visit.url, icon_rect) {
            icons::draw_icon(ui.painter(), icon_rect, Icon::Globe, palette.text_muted);
        }
        let labels = row
            .with_min_x(row.left() + 30.0)
            .with_max_x(row.right() - 4.0);
        if dense {
            text(ui, labels, title, 12.5, palette.text);
        } else {
            text(ui, band(labels, 1.0, 18.0), title, 12.5, palette.text);
            text(
                ui,
                band(labels, 18.0, 14.0),
                &crate::ui::host_of(&visit.url),
                10.5,
                palette.text_muted,
            );
        }
    }
    if shown.is_empty() {
        text(
            ui,
            band(rect, 37.0, 24.0),
            tr("newtab-nothing-visited-yet"),
            13.0,
            palette.text_muted,
        );
    }
}

fn pinned(
    ui: &Ui,
    chrome: &ChromeContext,
    palette: &Palette,
    rect: Rect,
    actions: &mut Vec<UiAction>,
) {
    heading(ui, rect, palette, Icon::Pin, tr("sidebar-pinned-tabs"));
    let tabs = chrome
        .browser
        .workspaces
        .iter()
        .flat_map(|space| &space.tabs)
        .filter(|tab| tab.pinned);
    const DISC: f32 = 42.0;
    const APART: f32 = 11.0;
    let mut count = 0;
    let columns = ((rect.width() + APART) / (DISC + APART)).floor().max(1.0) as usize;
    let rows = ((rect.height() - 30.0 + APART) / (DISC + APART))
        .floor()
        .max(1.0) as usize;
    let tabs: Vec<_> = tabs.take(columns * rows).collect();
    let used = tabs.len().div_ceil(columns) as f32;
    // In the middle of what the name leaves of the card.
    let spare = rect.height() - 30.0 - used * (DISC + APART) + APART;
    let light = Light::of(ui.painter(), palette.dark);
    for tab in tabs {
        let place = vec2((count % columns) as f32, (count / columns) as f32) * (DISC + APART);
        let disc = Rect::from_min_size(
            rect.min + vec2(0.0, 30.0 + (spare * 0.5).max(0.0)) + place,
            vec2(DISC, DISC),
        );
        let title = crate::ui::display_name(&tab.title, &tab.url);
        let response = ui
            .interact(disc, Id::unique(("newtab_pinned", tab.id)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
        let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
            response.id.with("lit"),
            response.hovered() || response.has_focus(),
            0.16 * palette.material.animation.min(1.0),
        ));
        let shown = disc.expand(1.5 * lit);
        let round = palette.rounding(Tier::Pill, shown);
        inset(ui.painter(), shown, round, palette, lit);
        light.over(ui.painter(), shown, round, 0.0);
        let mark = Rect::from_center_size(disc.center(), vec2(18.0, 18.0));
        if let Some(icon) = chrome.tab_icon(ui.ctx(), tab) {
            icon.paint(ui.painter(), mark, palette.dark, 1.0);
        } else {
            icons::draw_icon(ui.painter(), mark, Icon::Globe, palette.text_muted);
        }
        if response.on_hover_text(title).clicked() {
            actions.push(UiAction::SelectTab(tab.id));
        }
        count += 1;
    }
    if count == 0 {
        text(
            ui,
            band(rect, 37.0, 24.0),
            tr("newtab-pinned-empty"),
            13.0,
            palette.text_muted,
        );
    }
}

fn checklist(ui: &mut Ui, chrome: &mut ChromeContext, palette: &Palette, rect: Rect) {
    heading(ui, rect, palette, Icon::Todo, tr("newtab-checklist"));
    let list = band(rect, 30.0, rect.height() - 68.0);
    let mut body = ui.new_child(UiBuilder::new().id_salt("newtab_task_list").max_rect(list));
    body.set_clip_rect(ui.clip_rect().intersect(list));
    if chrome.library.tasks.is_empty() {
        text(
            ui,
            band(list, 0.0, 27.0),
            tr("newtab-checklist-empty"),
            13.0,
            palette.text_muted,
        );
    }
    let mut edit = None;
    egui::ScrollArea::vertical()
        .max_height(list.height())
        .auto_shrink([false, false])
        .show(&mut body, |ui| {
            for (index, task) in chrome.library.tasks.iter().enumerate() {
                let (row, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
                let remove = row.with_min_x(row.right() - 25.0);
                let check = row.with_max_x(remove.left() - 2.0);
                let response =
                    ui.interact(check, Id::unique(("newtab_task", index)), Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::CheckBox, true, task.done, &task.text)
                });
                if response.has_focus() {
                    icons::paint_focus(ui, palette, check, Tier::Control);
                }
                if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    edit = Some((index, false));
                }
                let done = glass::ease_out(ui.ctx().animate_bool_with_time(
                    Id::unique(("newtab_task_done", index)),
                    task.done,
                    0.2 * palette.material.animation.min(1.0),
                ));
                let tick =
                    Rect::from_center_size(check.left_center() + vec2(8.5, 0.0), vec2(16.0, 16.0));
                ui.painter().rect(
                    tick,
                    palette.rounding(Tier::Control, tick).min(5.0),
                    palette.accent.gamma_multiply(done),
                    Stroke::new(
                        1.2,
                        theme::mix(palette.text.gamma_multiply(0.38), palette.accent, done),
                    ),
                    StrokeKind::Inside,
                );
                if done > 0.0 {
                    icons::draw_icon(
                        ui.painter(),
                        Rect::from_center_size(tick.center(), vec2(11.0, 11.0) * done),
                        Icon::Check,
                        palette.ink_on(palette.accent).0,
                    );
                }
                let ink = theme::mix(palette.text, palette.text_muted, done);
                let mut job = egui::text::LayoutJob::simple_singleline(
                    task.text.clone(),
                    FontId::proportional(12.5),
                    ink,
                );
                job.sections[0].format.strikethrough = Stroke::new(done, ink);
                let from = check.left() + 25.0;
                job.wrap =
                    egui::text::TextWrapping::truncate_at_width((check.right() - from).max(0.0));
                let words = ui.painter().layout_job(job);
                ui.painter().galley(
                    pos2(from, check.center().y - words.size().y * 0.5),
                    words,
                    ink,
                );
                if button(
                    ui,
                    remove,
                    ("newtab_remove_task", index),
                    tr("newtab-delete-task"),
                    palette,
                )
                .on_hover_text(tr("newtab-delete-task"))
                .clicked()
                {
                    edit = Some((index, true));
                }
                draw_icon(ui, remove.center(), Icon::Close, palette.text_muted);
            }
        });
    if let Some((index, remove)) = edit {
        chrome.library.edit_task(index, remove);
        ui.ctx().request_repaint();
    }

    let input = band(rect, rect.height() - 32.0, 32.0);
    let id = Id::unique("newtab_task_draft");
    let mut draft = ui
        .ctx()
        .data(|data| data.get_temp::<String>(id))
        .unwrap_or_default();
    // The sign is in front, clear of the card's own handle in the corner.
    let add = Rect::from_center_size(input.left_center() + vec2(17.0, 0.0), vec2(24.0, 24.0));
    let response = line_edit(
        ui,
        input,
        palette,
        egui::TextEdit::singleline(&mut draft)
            .hint_text(tr("newtab-add-something"))
            .align(egui::Align2::LEFT_CENTER)
            .clip_text(true),
        20,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::TextInput, true, tr("newtab-add-task"))
    });
    let enter = response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
    let clicked = button(ui, add, "newtab_add_task", tr("newtab-add-task"), palette).clicked();
    draw_icon(ui, add.center(), Icon::Plus, palette.accent_ink());
    if (enter || clicked) && chrome.library.add_task(&draft) {
        draft.clear();
        response.request_focus();
        ui.ctx().request_repaint();
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, draft));
}

fn pulse(ui: &Ui, chrome: &ChromeContext, palette: &Palette, rect: Rect) {
    heading(
        ui,
        rect,
        palette,
        Icon::TrendUp,
        tr("newtab-workspace-pulse"),
    );
    let spaces = &chrome.browser.workspaces;
    if let Some(current) = spaces.get(chrome.browser.active_workspace) {
        text(
            ui,
            band(rect, 27.0, 24.0),
            &current.name,
            14.0,
            palette.text_muted,
        );
    }
    let stats = [
        (spaces.len(), tr("newtab-workspaces")),
        (
            spaces.iter().map(|space| space.tabs.len()).sum(),
            tr("newtab-stat-tabs"),
        ),
        (
            spaces
                .iter()
                .flat_map(|space| &space.tabs)
                .filter(|tab| tab.pinned)
                .count(),
            tr("newtab-stat-pinned"),
        ),
    ];
    let width = (rect.width() - 14.0) / 3.0;
    let height = (rect.height() - 52.0).clamp(24.0, 77.0);
    for (index, (value, label)) in stats.into_iter().enumerate() {
        let box_rect = Rect::from_min_size(
            rect.min + vec2((width + 7.0) * index as f32, 52.0),
            vec2(width, height),
        );
        inset(
            ui.painter(),
            box_rect,
            palette.rounding(Tier::Field, box_rect),
            palette,
            0.0,
        );
        let body = box_rect.shrink2(vec2(8.0, 0.0));
        text(
            ui,
            band(body, 2.0, height - 19.0),
            &value.to_string(),
            (height - 22.0).clamp(14.0, 28.0),
            palette.text,
        );
        text(
            ui,
            band(body, height - 19.0, 17.0),
            label,
            10.5,
            palette.text_muted,
        );
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn glass_surface(ui: &Ui, rect: Rect, palette: &Palette, role: Role) -> Surface {
    glass_surface_at(ui, rect, palette, role, 1.0)
}

/// AppKit supplies the glass itself. The fallback includes the tint in its
/// core, which already carries the accent except on clear glass in daylight.
fn glass_tint(palette: &Palette, native: bool) -> Color32 {
    let clear = palette.translucency == Translucency::LiquidGlass;
    let share = if clear && palette.appearance.base != theme::Base::Basic {
        0.08 + 0.04 * palette.appearance.candy_t()
    } else {
        0.0
    };
    if native {
        palette.accent.gamma_multiply(share)
    } else if clear && !palette.dark {
        theme::mix(Color32::WHITE, palette.accent, share)
    } else {
        palette.surface
    }
}

/// A surface that is `there` of the way in.
pub(crate) fn glass_surface_at(
    ui: &Ui,
    rect: Rect,
    palette: &Palette,
    role: Role,
    there: f32,
) -> Surface {
    let clear = palette.translucency == Translucency::LiquidGlass;
    let native = Surface::begin_page(ui, clear).fade(there);
    let tint = glass_tint(palette, native.is_native());
    let radius = f32::from(role.radius()).min(rect.size().min_elem() * 0.5);
    let mut painter = ui.painter().clone();
    if native.is_native() {
        // The native capture fades the wash and its contents together.
        painter.set_opacity(1.0);
        painter.rect_filled(rect, radius, tint);
    } else {
        painter.multiply_opacity(there);
        let solid = palette.translucency == Translucency::Solid;
        let edge = if solid {
            palette.border
        } else {
            Color32::TRANSPARENT
        };
        glass::paint(
            &painter,
            rect,
            palette,
            Glass::tier(Tier::Card)
                .tint(tint)
                .radius_exact(radius as u8)
                .strength(match (clear, palette.dark) {
                    (false, _) => 1.0,
                    (true, true) => 0.62,
                    (true, false) => 0.9,
                })
                .border(edge)
                .opaque(palette.surface)
                .unlit(),
        );
        if !solid {
            if !clear {
                grain::frost(&painter, rect, radius.into(), palette.dark);
            }
            rim::rest(&painter, rect, radius, palette.dark, clear);
        }
    }
    native
}

/// A part set into a card or a field: a key, a figure, somewhere to type.
/// `lit` is how much of the accent it has.
fn inset(painter: &egui::Painter, rect: Rect, radius: f32, palette: &Palette, lit: f32) {
    let (fill, edge) = if palette.dark {
        (0.055, 0.11)
    } else {
        (0.045, 0.12)
    };
    let part = |plain: f32, chosen: f32| {
        theme::mix(palette.text, palette.accent, lit)
            .gamma_multiply(egui::lerp(plain..=chosen, lit))
    };
    painter.rect(
        rect,
        radius,
        part(fill, 0.16),
        Stroke::new(1.0, part(edge, 0.50)),
        StrokeKind::Inside,
    );
}

/// `label` in small capitals, as the names of cards and groups are set.
pub(crate) fn small_capitals(label: &str, ink: Color32) -> egui::text::LayoutJob {
    egui::text::LayoutJob::single_section(
        label.to_uppercase(),
        egui::TextFormat {
            font_id: FontId::proportional(11.0),
            color: ink,
            extra_letter_spacing: 0.9,
            ..Default::default()
        },
    )
}

/// A card's name in small capitals, and its sign on the other side. The sign
/// makes way for the card's controls, which come up in its place.
fn heading(ui: &Ui, rect: Rect, palette: &Palette, glyph: Icon, label: &str) {
    let line = band(rect, 0.0, 20.0);
    let ink = theme::mix(palette.text_muted, palette.text, 0.35);
    let mut job = small_capitals(label, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width((line.width() - 26.0).max(0.0));
    let name = ui.painter().layout_job(job);
    ui.painter().galley(
        line.left_center() - vec2(0.0, name.size().y * 0.5),
        name,
        palette.text,
    );
    let away = ui.ctx().animate_bool_with_time(
        Id::unique("newtab_heading").with(label),
        ui.rect_contains_pointer(rect.expand(15.0)),
        0.14 * palette.material.animation.min(1.0),
    );
    draw_icon(
        ui,
        line.right_center() - vec2(8.0, 0.0),
        glyph,
        palette.accent_ink().gamma_multiply(1.0 - away),
    );
}

/// A line to type in, set into a card. The edge takes the pointer's light as
/// a card's does, and keeps it while the field has the keyboard. `lead` is the
/// room kept before the words, for a sign.
fn line_edit(
    ui: &mut Ui,
    rect: Rect,
    palette: &Palette,
    edit: egui::TextEdit<'_>,
    lead: i8,
) -> egui::Response {
    let light = Light::of(ui.painter(), palette.dark);
    let radius = palette.rounding(Tier::Field, rect);
    let under = ui.painter().add(egui::Shape::Noop);
    let response = ui.put(
        rect,
        edit.frame(egui::Frame::NONE.inner_margin(egui::Margin {
            left: 11 + lead,
            ..egui::Margin::symmetric(11, 5)
        }))
        .background_color(Color32::TRANSPARENT)
        .text_color(palette.text),
    );
    let lit = ui.ctx().animate_bool_with_time(
        response.id.with("lit"),
        response.has_focus(),
        0.18 * palette.material.animation.min(1.0),
    );
    let rect = response.rect.union(rect);
    let (fill, edge) = if palette.dark {
        (Color32::WHITE.gamma_multiply(0.055), 0.11)
    } else {
        (Color32::WHITE.gamma_multiply(0.50), 0.13)
    };
    ui.painter().set(
        under,
        egui::epaint::RectShape::new(
            rect,
            radius,
            fill,
            Stroke::new(1.0, palette.text.gamma_multiply(edge)),
            StrokeKind::Inside,
        ),
    );
    light.over(ui.painter(), rect, radius, lit);
    response
}

fn button(
    ui: &Ui,
    rect: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    palette: &Palette,
) -> egui::Response {
    button_as(
        ui,
        rect,
        palette.rounding(Tier::Pill, rect),
        id,
        label,
        palette,
    )
}

/// A whole card one row high, to press.
fn card_button(
    ui: &Ui,
    rect: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    palette: &Palette,
) -> egui::Response {
    let radius = f32::from(Role::DashboardControl.radius()).min(rect.size().min_elem() * 0.5);
    button_as(ui, rect, radius, id, label, palette)
}

fn button_as(
    ui: &Ui,
    rect: Rect,
    radius: f32,
    id: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    palette: &Palette,
) -> egui::Response {
    let response = ui.interact(rect, Id::unique(id), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if response.hovered() || response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, radius, palette.accent.gamma_multiply(0.13));
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, palette.accent),
            StrokeKind::Inside,
        );
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn band(rect: Rect, y: f32, height: f32) -> Rect {
    Rect::from_min_size(rect.min + vec2(0.0, y), vec2(rect.width(), height))
}

fn draw_icon(ui: &Ui, center: egui::Pos2, icon: Icon, ink: egui::Color32) {
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(center, vec2(16.0, 16.0)),
        icon,
        ink,
    );
}

fn text(ui: &Ui, rect: Rect, label: &str, size: f32, ink: egui::Color32) {
    overlay_glass::row_label(ui, rect, label, FontId::proportional(size), ink);
}

fn centered_text(ui: &Ui, rect: Rect, label: &str, size: f32, ink: Color32) {
    let mut job =
        egui::text::LayoutJob::simple_singleline(label.to_owned(), FontId::proportional(size), ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width().max(0.0));
    let galley = ui.painter().layout_job(job);
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, ink);
}

#[test]
fn dashboard_glass_follows_the_accent_without_tinting_plain_or_solid_surfaces() {
    use theme::{AccentColor, Appearance, Base, ThemeMode};

    for dark in [false, true] {
        let palette = |base, accent| {
            let appearance = Appearance {
                base,
                translucency: Translucency::LiquidGlass,
                ..Appearance::default()
            };
            theme::resolve(ThemeMode::Auto, dark, accent, &appearance)
        };
        for base in [Base::Neutral, Base::Crisp] {
            let red = palette(base, AccentColor::Custom(230, 40, 40));
            let blue = palette(base, AccentColor::Custom(40, 40, 230));
            for native in [false, true] {
                let warm = glass_tint(&red, native);
                let cool = glass_tint(&blue, native);
                assert!(warm.r() > warm.b() && cool.b() > cool.r());
                assert_eq!(warm.a(), cool.a());
                assert_eq!(warm.a() < 255, native);
            }
            for material in [Translucency::Solid, Translucency::Frosted] {
                let p = red.with_translucency(material);
                assert_eq!(glass_tint(&p, false), p.surface);
            }
        }
        let plain = palette(Base::Basic, AccentColor::Rose);
        assert_eq!(glass_tint(&plain, true), Color32::TRANSPARENT);
        let fallback = glass_tint(&plain, false);
        assert_eq!(fallback, if dark { plain.surface } else { Color32::WHITE });
    }
}
