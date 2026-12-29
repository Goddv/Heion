//! Settings › Home & New Tab.

use super::*;

pub(super) fn settings_new_tab(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, "settings-new-tabs", |ui| {
        let mut changed = choice_row(
            ui,
            palette,
            tr("settings-open-with"),
            None,
            &mut chrome.settings.new_tab_page,
            &[NewTabPage::HeionPage, NewTabPage::Homepage],
            |page| match page {
                NewTabPage::HeionPage => tr("settings-heion-page"),
                NewTabPage::Homepage => tr("settings-homepage"),
            },
        );
        let focus = super::target_requested(ui, "settings-homepage");
        super::target_row(ui, "settings-homepage", |ui| {
            let homepage = tr("settings-homepage");
            setting_row(ui, palette, homepage, None, |ui| {
                let field = crate::overlay_glass::text_field(
                    ui,
                    TextEdit::singleline(&mut chrome.settings.homepage)
                        .font(FontId::proportional(13.0))
                        .desired_width((ui.available_width() - 24.0).clamp(1.0, 250.0)),
                )
                .response;
                field.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::TextInput, true, homepage)
                });
                if focus {
                    field.request_focus();
                }
                if field.lost_focus() {
                    actions.push(UiAction::SettingsChanged);
                }
            });
        });
        let widgets = &mut chrome.settings.new_tab_show_widgets;
        let label = tr("newtab-customize-widgets");
        changed |= super::target_row(ui, "newtab-customize-widgets", |ui| {
            switch(ui, widgets, label, None, palette)
        });
        if changed {
            actions.push(UiAction::SettingsChanged);
        }
    });
    settings_section(ui, palette, "newtab-backdrop", |ui| {
        if chrome.settings.new_tab_page == NewTabPage::Homepage {
            note(ui, palette, tr("settings-homepage-active"));
            ui.add_space(8.0);
        }
        preview(ui, chrome, palette);
        ui.add_space(8.0);
        super::target_row(ui, "newtab-wallpaper-animate", |ui| {
            let animate = &mut chrome.settings.new_tab_animate_background;
            let label = tr("newtab-wallpaper-animate");
            let paused = *animate && palette.material.animation <= 0.0;
            let description = paused.then(|| tr("settings-wallpaper-paused"));
            if switch(ui, animate, label, description, palette) {
                actions.push(UiAction::SettingsChanged);
            }
            if paused
                && widgets::action_button(ui, palette, Icon::Sliders, tr("settings-motion"), false)
                    .clicked()
            {
                actions.push(UiAction::OpenSetting("settings-motion"));
            }
        });
        ui.add_space(8.0);
        crate::ui::backdrops::gallery(ui, chrome, palette, actions);
    });
}

/// The start page in small, as the choices around it leave it: its backdrop,
/// and its cards while it has any. Faded while new tabs open on something
/// else.
fn preview(ui: &mut Ui, chrome: &ChromeContext, palette: &Palette) {
    let width = ui.available_width();
    let size = vec2(width, (width * 0.36).clamp(130.0, 240.0).round());
    let (at, _) = ui.allocate_exact_size(size, Sense::hover());
    let ease = |name: &str, on: bool| {
        glass::ease_out(ui.ctx().animate_bool_with_time(
            ui.scope_id().with(name),
            on,
            palette.material.animation * 1.5,
        ))
    };
    let used = ease(
        "used",
        chrome.settings.new_tab_page == NewTabPage::HeionPage,
    );
    let cards = ease("cards", chrome.settings.new_tab_show_widgets);
    let mut painter = ui.painter().with_clip_rect(at);
    painter.multiply_opacity(0.4 + 0.6 * used);
    let radius = palette.corner(Tier::Card);
    let background = chrome.settings.new_tab_background;
    let photo = chrome.wallpaper.photo();
    let shown = crate::newtab::page_palette(chrome, background);
    crate::newtab::paint_thumbnail(&painter, at, radius, &shown, background, photo.as_ref());

    let words = crate::newtab_hero::bare_ink(palette, background.pictured(palette.dark));
    let k = (at.height() / 70.0).min(width / 150.0);
    let middle = at.center() - vec2(0.0, 9.0 * k * cards);
    super::setup::start_page_sketch(&painter, palette, middle, k, words);
    if cards > 0.0 {
        let card = vec2(27.0, 13.0) * k;
        let step = card.x + 4.0 * k;
        for index in 0..4 {
            let along = (index as f32 - 1.5) * step;
            let place = middle + vec2(along, 21.0 * k + 5.0 * k * (1.0 - cards));
            super::setup::pane_sketch(
                &painter,
                palette,
                Rect::from_center_size(place, card),
                f32::from(palette.radius(Tier::Tile)) / 8.0 * k,
                words,
                cards,
            );
        }
    }
    painter.rect_stroke(
        at,
        radius,
        Stroke::new(1.0, palette.hairline()),
        StrokeKind::Inside,
    );
}
