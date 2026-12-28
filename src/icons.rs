//! Icon rendering. All chrome iconography comes from the Phosphor icon set
//! (https://phosphoricons.com, MIT), vendored as a font at
//! `assets/fonts/Phosphor.ttf` and registered with egui as its own font
//! family, so icons are drawn as text and stay crisp at any DPI.

use egui::{
    Align2, Color32, CursorIcon, FontFamily, FontId, Painter, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, vec2,
};

use crate::phosphor::glyph;
use crate::theme::{Palette, Tier};

/// The egui font family the Phosphor face is registered under.
pub const PHOSPHOR_FAMILY: &str = "phosphor";

pub fn phosphor_font(size: f32) -> FontId {
    // `FontFamily::Name` holds an `Arc<str>`, so `.into()` on a `&str`
    // allocates — once per icon, per frame, across some sixty call sites in the
    // chrome. Cloning a shared one is a refcount bump instead.
    static FAMILY: std::sync::LazyLock<FontFamily> =
        std::sync::LazyLock::new(|| FontFamily::Name(PHOSPHOR_FAMILY.into()));
    FontId::new(size, FAMILY.clone())
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(dead_code)] // The full pack vocabulary; not every glyph is placed yet.
pub enum Icon {
    Back,
    Forward,
    Reload,
    Plus,
    Close,
    Gear,
    Globe,
    Search,
    Home,
    Download,
    Pin,
    Trash,
    Clock,
    Folder,
    FolderOpen,
    Check,
    CaretUp,
    CaretDown,
    CaretRight,
    Pause,
    Play,
    XCircle,
    CheckCircle,
    Palette,
    Sliders,
    Info,
    Browser,
    FileArrowDown,
    ExternalLink,
    Warning,
    Sidebar,
    Star,
    Lock,
    History,
    Extensions,
    // ── The new tab page's vocabulary.
    Apps,
    Note,
    Todo,
    CheckSquare,
    Square,
    Image,
    Mountains,
    Shuffle,
    World,
    Music,
    Speaker,
    SpeakerLow,
    SpeakerNone,
    SpeakerX,
    Stack,
    Pencil,
    Microphone,
    DragHandle,
    Resize,
    Calendar,
    TrendUp,
    Recent,
    Reset,
    Minus,
    Link,
    Copy,
    SkipBack,
    SkipForward,
    Sync,
    LockOpen,
    ShieldCheck,
    ShieldWarning,
    UserCircle,
    UserPlus,
    Camera,
    Sparkle,
    Tabs,
    Moon,
    Sun,
    Memory,
    Briefcase,
    BookOpen,
    Code,
    Cart,
    Airplane,
    Game,
    Graduation,
    Newspaper,
    Film,
    ForkKnife,
    Heart,
    Wallet,
    Flask,
    Chats,
    Barbell,
    PawPrint,
    Car,
    Lightbulb,
    Heartbeat,
    Plant,
    Rocket,
    Gift,
    ChartLine,
    Wrench,
    Users,
    Television,
    Bug,
    Cloud,
    Brain,
    Bell,
    BellRinging,
    More,
}

impl Icon {
    pub fn glyph(self) -> &'static str {
        match self {
            Icon::More => glyph::DOTSTHREE,
            Icon::Bell => glyph::BELL,
            Icon::BellRinging => glyph::BELLRINGING,
            Icon::Star => glyph::STAR,
            Icon::Lock => glyph::LOCK,
            Icon::History => glyph::CLOCK,
            Icon::Extensions => glyph::PUZZLE,
            Icon::Back => glyph::ARROWLEFT,
            Icon::Forward => glyph::ARROWRIGHT,
            Icon::Reload => glyph::RELOAD,
            Icon::Plus => glyph::PLUS,
            Icon::Close => glyph::CLOSE,
            Icon::Gear => glyph::GEAR,
            Icon::Globe => glyph::GLOBE,
            Icon::Search => glyph::SEARCH,
            Icon::Home => glyph::HOUSE,
            Icon::Download => glyph::DOWNLOAD,
            Icon::Pin => glyph::PIN,
            Icon::Trash => glyph::TRASH,
            Icon::Clock => glyph::CLOCK,
            Icon::Folder => glyph::FOLDER,
            Icon::FolderOpen => glyph::FOLDEROPEN,
            Icon::Check => glyph::CHECK,
            Icon::CaretUp => glyph::CARETUP,
            Icon::CaretDown => glyph::CARETDOWN,
            Icon::CaretRight => glyph::CARETRIGHT,
            Icon::Pause => glyph::PAUSE,
            Icon::Play => glyph::PLAY,
            Icon::XCircle => glyph::XCIRCLE,
            Icon::CheckCircle => glyph::CHECKCIRCLE,
            Icon::Palette => glyph::PALETTE,
            Icon::Sliders => glyph::SLIDERS,
            Icon::Info => glyph::INFO,
            Icon::Browser => glyph::BROWSER,
            Icon::FileArrowDown => glyph::FILEARROWDOWN,
            Icon::ExternalLink => glyph::EXTERNALLINK,
            Icon::Warning => glyph::WARNING,
            Icon::Sidebar => glyph::SIDEBAR,
            Icon::Apps => glyph::SQUARESFOUR,
            Icon::Note => glyph::NOTEPENCIL,
            Icon::Todo => glyph::LISTCHECKS,
            Icon::CheckSquare => glyph::CHECKSQUARE,
            Icon::Square => glyph::SQUARE,
            Icon::Image => glyph::IMAGE,
            Icon::Mountains => glyph::MOUNTAINS,
            Icon::Shuffle => glyph::SHUFFLE,
            Icon::World => glyph::GLOBEHEMISPHERE,
            Icon::Music => glyph::MUSICNOTES,
            Icon::Speaker => glyph::SPEAKERHIGH,
            Icon::SpeakerLow => glyph::SPEAKERLOW,
            Icon::SpeakerNone => glyph::SPEAKERNONE,
            Icon::SpeakerX => glyph::SPEAKERX,
            Icon::Stack => glyph::STACK,
            Icon::Pencil => glyph::PENCIL,
            Icon::Microphone => glyph::MICROPHONE,
            Icon::DragHandle => glyph::DOTSSIX,
            Icon::Resize => glyph::CORNERSOUT,
            Icon::Calendar => glyph::CALENDAR,
            Icon::TrendUp => glyph::TRENDUP,
            Icon::Recent => glyph::CLOCKCOUNTER,
            Icon::Reset => glyph::ARROWCOUNTER,
            Icon::Copy => glyph::COPY,
            Icon::Minus => glyph::MINUS,
            Icon::Link => glyph::LINK,
            Icon::SkipBack => glyph::SKIPBACK,
            Icon::SkipForward => glyph::SKIPFORWARD,
            Icon::Sync => glyph::SYNC,
            Icon::LockOpen => glyph::LOCKOPEN,
            Icon::ShieldCheck => glyph::SHIELDCHECK,
            Icon::ShieldWarning => glyph::SHIELDWARNING,
            Icon::UserCircle => glyph::USERCIRCLE,
            Icon::UserPlus => glyph::USERPLUS,
            Icon::Camera => glyph::CAMERA,
            Icon::Sparkle => glyph::SPARKLE,
            Icon::Tabs => glyph::TABS,
            Icon::Moon => glyph::MOON,
            Icon::Sun => glyph::SUN,
            Icon::Memory => glyph::MEMORY,
            Icon::Briefcase => glyph::BRIEFCASE,
            Icon::BookOpen => glyph::BOOKOPEN,
            Icon::Code => glyph::CODE,
            Icon::Cart => glyph::CART,
            Icon::Airplane => glyph::AIRPLANE,
            Icon::Game => glyph::GAME,
            Icon::Graduation => glyph::GRADUATION,
            Icon::Newspaper => glyph::NEWSPAPER,
            Icon::Film => glyph::FILM,
            Icon::ForkKnife => glyph::FORKKNIFE,
            Icon::Heart => glyph::HEART,
            Icon::Wallet => glyph::WALLET,
            Icon::Flask => glyph::FLASK,
            Icon::Chats => glyph::CHATS,
            Icon::Barbell => glyph::BARBELL,
            Icon::PawPrint => glyph::PAWPRINT,
            Icon::Car => glyph::CAR,
            Icon::Lightbulb => glyph::LIGHTBULB,
            Icon::Heartbeat => glyph::HEARTBEAT,
            Icon::Plant => glyph::PLANT,
            Icon::Rocket => glyph::ROCKET,
            Icon::Gift => glyph::GIFT,
            Icon::ChartLine => glyph::CHARTLINE,
            Icon::Wrench => glyph::WRENCH,
            Icon::Users => glyph::USERS,
            Icon::Television => glyph::TELEVISION,
            Icon::Bug => glyph::BUG,
            Icon::Cloud => glyph::CLOUD,
            Icon::Brain => glyph::BRAIN,
        }
    }
}

/// Draw an icon centred in `rect`, sized to the rect's height.
pub fn draw_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon.glyph(),
        phosphor_font(rect.height()),
        color,
    );
}

/// Draw an icon centred on `centre`, `size` high, scaled by `scale` and
/// turned `angle` radians about its centre.
pub fn draw_icon_turned(
    painter: &Painter,
    centre: egui::Pos2,
    size: f32,
    icon: Icon,
    color: Color32,
    scale: f32,
    angle: f32,
) {
    let galley =
        painter.layout_no_wrap(icon.glyph().to_owned(), phosphor_font(size * scale), color);
    let top_left = centre - galley.size() * 0.5;
    painter.add(
        egui::epaint::TextShape::new(top_left, galley, color)
            .with_angle_and_anchor(angle, Align2::CENTER_CENTER),
    );
}

/// A bare icon with hover feedback and a slightly smaller glyph when pressed.
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    palette: &Palette,
    enabled: bool,
) -> Response {
    let (_, response) = ui.allocate_exact_size(
        vec2(size + 12.0, size + 8.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );

    paint_icon_button(ui, &response, icon, size, palette);
    response
}

pub(crate) fn paint_icon_button(
    ui: &Ui,
    response: &Response,
    icon: Icon,
    size: f32,
    palette: &Palette,
) {
    let enabled = response.enabled() && response.sense.senses_click();
    let duration = palette.material.animation.min(0.12);
    let hover = crate::glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        enabled && response.hovered(),
        duration,
    ));
    let pressed = enabled && response.is_pointer_button_down_on();
    let press = crate::glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("press"),
        pressed,
        if pressed { duration * 0.25 } else { duration },
    ));
    if hover > 0.0 {
        ui.painter().rect_filled(
            response.rect,
            palette.corner(Tier::Row),
            palette.surface_hover.gamma_multiply(hover),
        );
    }
    let color = if enabled {
        crate::theme::mix(palette.text_muted, palette.text, hover)
    } else {
        palette.text_muted.gamma_multiply(0.35)
    };
    let size = size * (1.0 - 0.10 * press);
    draw_icon(
        ui.painter(),
        Rect::from_center_size(response.rect.center(), vec2(size, size)),
        icon,
        color,
    );
    if enabled && response.has_focus() {
        paint_focus(ui, palette, response.rect, Tier::Row);
    }
    if enabled {
        response.clone().on_hover_cursor(CursorIcon::PointingHand);
    }
}

/// Icon-only controls with a persistent selection. An idle tool has no
/// separate bezel. Use the same state transitions for custom pane glyphs.
pub(crate) fn tool_ink(ui: &Ui, response: &Response, palette: &Palette, selected: bool) -> Color32 {
    if !response.enabled() || !response.sense.senses_click() {
        return palette.text_muted.gamma_multiply(0.38);
    }
    let ease = |part, state| {
        crate::glass::ease_out(ui.ctx().animate_bool_with_time(
            response.id.with(part),
            state,
            palette.material.animation.min(0.16),
        ))
    };
    let chosen = ease("chosen", selected);
    let over = ease("over", response.hovered() || response.has_focus());
    let pressed = ease("held", response.is_pointer_button_down_on());
    let rect = response.rect;
    let radius = palette.rounding(Tier::Row, rect);
    ui.painter().rect_filled(
        rect,
        radius,
        palette.text.gamma_multiply(0.07 * over + 0.07 * pressed),
    );
    ui.painter()
        .rect_filled(rect, radius, palette.accent.gamma_multiply(0.2 * chosen));
    if response.has_focus() {
        paint_focus(ui, palette, rect, Tier::Row);
    }
    response.clone().on_hover_cursor(CursorIcon::PointingHand);
    crate::theme::mix(
        crate::theme::mix(palette.text_muted, palette.text, over),
        palette.accent_ink(),
        chosen,
    )
}

pub(crate) fn labelled_button(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    palette: &Palette,
    enabled: bool,
    label: &str,
) -> Response {
    let response = icon_button(ui, icon, size, palette, enabled);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    crate::overlay_glass::tooltip(response, palette, label)
}

pub fn paint_focus(ui: &Ui, palette: &Palette, rect: Rect, tier: Tier) {
    ui.painter().rect_stroke(
        rect,
        palette.corner(tier),
        Stroke::new(1.5_f32, palette.accent_ink()),
        StrokeKind::Inside,
    );
}
