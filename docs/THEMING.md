# The theme engine

In [Settings](SETTINGS.md), you can change the colours and motion of the
browser independently of the tab layout. **Appearance** controls the theme,
base, window material, accent, Space colours, motion and page frame.
**Tabs & Sidebar** controls layout. **Home & New Tab** controls wallpapers
and widgets.

The Fjord scene uses the accent for the aurora and its reflection. In light
mode, Horizon and Wave keep the background pale and concentrate the accent
in the moving aurora and waves. Apple aerials keep the colours of the
original movie.

Use shared buttons for actions such as the links in `heion://updates`.
The primary action follows the active accent. Its outline and focus ring
should follow the same platform corner radius as the fill.

`settings.json` stores the base in [`Appearance`] and keeps the existing
`sidebar_material` key for the shared window material.

[`Appearance`]: ../heion-core/src/theme.rs

## The idea

A theme decides two things and they are kept apart.

**A `Palette` is what colour things are.** Background, surface, accent, text,
border, shadow. It comes out of [`theme::resolve`](../heion-core/src/theme.rs), which takes
the mode (Auto/Light/Dark), what the system says, and the accent.

**A `Material` is how things are built.** How opaque a surface is, whether it
has a sheen, how far a shadow reaches, whether it frosts what is
behind it and by how much, row heights, control padding, animation time. One
constant — `Material::HEION` — carries all of it.

Nothing in the drawing code holds a radius or an opacity of its own. Every
surface is drawn by `glass::shapes`, which is handed the palette it needs
anyway, and reads the material off it. So a material reaches every surface in
the application without a single function signature changing.

```rust
// A card, a menu and a text field, each asking for its class rather than
// for a number.
glass::shapes(rect, palette, Glass::of(Surface::Card));
glass::shapes(rect, palette, Glass::of(Surface::Menu).radius(Tier::Panel));
glass::shapes(rect, palette, Glass::of(Surface::Input));
```

## Classes

Surfaces have a class, the way an element has one in CSS, and the class carries
the values rather than the call site.

| Class | What it is | Why it differs |
| --- | --- | --- |
| `Surface::Card` | A card, a widget, a tile | The default weight |
| `Surface::Menu` | A floating panel: menu, popup, tray | Never heavier than a card, or it stops reading as the same glass |
| `Surface::Input` | Anything you type into | Heaviest — what is behind a text field competes with what you are reading |

## Corners

Everything rounds the way its own system does. An element says what it *is*, a
`Tier`, and `theme::CORNERS` says how round that is where Heion was built:

| `Tier` | What it is | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| `Hairline` | Bars and marks a few points thick | 2 | 2 | 2 |
| `Control` | Small hit targets, up to about 24 points | 8 | 4 | 6 |
| `Row` | List rows, menu rows, ordinary buttons | 10 | 4 | 9 |
| `Field` | Anything you type into | 12 | 4 | 9 |
| `Tooltip` | Tooltips | 10 | 4 | 9 |
| `Card` | Cards and groups | 12 | 8 | 12 |
| `Panel` | The page's card and other large panels | 14 | 8 | 12 |
| `Menu` | Menus and popups | 14 | 8 | 15 |
| `Floating` | Panels out over the page | 18 | 8 | 15 |
| `Dialog` | Dialogs | 20 | 8 | 15 |
| `Tile` | The new tab page's cards | 23 | 8 | 12 |
| `Hero` | The new tab page's search field | 27 | 8 | 27 |
| `Pill` | Buttons that stand alone | capsule | 4 | capsule |
| `Window` | The window itself | 16 | 8 | 15 |

Windows' numbers are WinUI's `ControlCornerRadius` and `OverlayCornerRadius`,
and Linux's are libadwaita's button, card and popover corners. The Mac has no
published numbers; its column is Heion's own, but for the window.

- `palette.radius(tier)` is the number and `palette.corner(tier)` the same as a
  `CornerRadius`.
- `palette.rounding(tier, rect)` is for an element whose size varies: the
  tier's corner, and at most a capsule. Use it instead of half the height,
  which is a capsule on Windows too.
- Numbers of its own are only for a true circle, such as a colour swatch or a
  switch's thumb, and for hairlines and drawn glyphs.

What holds something is at least as round as what it holds; a test keeps the
three columns to that.

**The window's own corner is the system's to draw.** The chrome cannot argue
with it: painting a different radius at the same corner does not replace it,
it puts a second arc beside it. `theme::window_radius` is what the page takes
where it meets the window: 16 points on macOS, 10 before macOS 26, 8 on
Windows, and 15 on Wayland, where Heion rounds the window itself. On X11, and
on Linux while the window is maximised or full screen, it is square.

A page in full-page mode takes that corner on all four sides and no gap at all,
whatever the seam says: `Palette::fills_window` is stamped from the layout the
same way the translucency setting is, because there is no chrome there for a
gap to be between.

`Glass::tier(Tier::Card)` is the usual way to ask. `Glass::new(10)` still takes
a literal, for the handful of radii derived from something else — a pill whose
corners are half its height.

## Translucency

`Translucency` is part of the material selected for the platform. On macOS
the browser follows Reduce Transparency. On supported Windows systems it
requests [Mica or Acrylic](WINDOWS-MATERIALS.md). **Appearance → Base**
shows the available window materials with the sidebar docked or hidden.

The material controls several parts of the window.

- what the *window* asks the platform for (`SystemBackdrop::Opaque` or
  `Frosted`),
- the tint over the window's own chrome,
- the tint on everything the material draws over that chrome,
- the use of AppKit glass for dialogs, menus, popovers, and floating controls
  with `LiquidGlass` on macOS 26 and later.

A material can opt out (`translucency: false`) and then the setting does
nothing, which is what a flat desktop toolkit wants.

**Solid means opaque.** `glass::shapes` refuses to frost under it whatever else
it is told, and the window skips the backdrop capture entirely — the readback,
the blur and the upload all cost nothing rather than a little.

## Frosting

egui cannot blur a shape's backdrop as it draws it, and does not have to. The
palette carries a `Backdrop`: a texture that has already been blurred, the
rectangle it covers, the uv within it, how far it has arrived, a coarse
luminance map, and how far past its own edges it may be sampled.

Whoever draws something worth frosting against hands one to the palette, and
from that point every glass surface inside it samples the same copy through the
same mapping. Nothing at the call sites changes.

Three things supply one:

| Behind | Copy taken from | Where |
| --- | --- | --- |
| The web page | The framebuffer, right after the engine blits | `src/backdrop.rs` |
| The new tab page | The framebuffer, right after its backdrop is painted | `src/newtab.rs` |
| Settings | The framebuffer, after its base and nav column | `src/ui/settings_page.rs` |

The moment matters more than the place. Shapes within a layer are drawn in the
order they were added, so a copy taken straight after the page's background —
and before anything sits on it — is the one thing that keeps a surface from
frosting against its own previous reflection.

### Reach

A backdrop can be sampled a stated distance beyond its own rectangle
(`Palette::reaching`). Cards anchored to sidebar buttons can sample the page
from beside it. The sampler clamps these samples to the
page edge.

Reach is a distance, not a licence: a menu at the far end of the window still
finds nothing.

### Holding the theme

A tint thin enough to be glass is not thick enough to keep its identity. A dark
menu at a fifth of its own colour, opened over a white page, is four fifths
white — still frosted, still blurred, and no longer a dark menu.

`Palette::tint_over` thickens the tint exactly as far as it must to keep the
surface on its own side of the middle, and no further. Over a page the theme
already agrees with, it changes nothing.

Two numbers make a surface's weight and both are easy to miss: the material's
fill, which is the core's own alpha, and the class tint, which scales the whole
finished surface afterwards. `Palette::nominal_tint` names the product. Code
that reads only one of them is wrong by a factor of three, which is a mistake
this codebase has actually made.

### Text over a backdrop

`Palette::over(rect)` returns the palette with text chosen for whatever is
behind that rectangle, and `prefers_light_ink` answers the question directly.
It picks by WCAG contrast ratio rather than a brightness threshold — the
crossover is not at half — with hysteresis, so text does not flip as a page
scrolls past it.

It is a backstop rather than the main event. When the tint can hold the theme,
the theme's own text is right; the rule earns its place for materials that
cannot pull far enough, which is exactly what a mid-tone third-party theme will
be.

## The arrangement

`Appearance` holds the palette and surface settings.
`Appearance::material` turns it into a [`Material`], which is what the
drawing code has always asked. It uses `Material::HEION` as its base rather
than a blank one: the fields the panel does not offer — how much heavier a
surface gets at full strength, how far a shadow reaches, row height, control
padding — were tuned against each other, and there is nothing to be gained by
making each of them a slider nobody moves.

Three of them are derived rather than offered, because offering them separately
would only be a way to get them wrong:

- **Menu and Input fills** keep their ratio to the card's. About 0.62 and 1.13,
  taken from `Material::HEION` rather than written out, so an arrangement at
  the shipped fill reproduces exactly the three numbers the material has always
  had.
- **The light theme's sheen** keeps its ratio to the dark one's. The same wash
  that reads as a sheen over near-black is invisible over near-white.
- **`frosts`** is `translucency.is_translucent() && blur > 0`. Translucent and
  blurred are two different things, and the panel lets them come apart: a
  material may be see-through and refract nothing at all.

## Presets

Five named arrangements remain in code, defined by `Preset::appearance`. No
platform offers them as a choice any more: first-run setup has no Look step and
the Appearance page has no preset row. They are the starting points that
defaults and settings migrations are built from. The platform selects
the native material on macOS and on Windows with a system backdrop.
Linux and Windows without a system backdrop use the portable material.

| Preset | What it is |
| --- | --- |
| **Heion** | The one that is finished: the chrome laid on the page, favicons down the spine, every motion on, and the accent taken from the space you are in. **The colours are still the ones that shipped** — `candy` is the only field the palette reads for them and it has not moved — and there is a test pinning them for all ten accents in both themes. |
| `Candy` | The accent as a light source, with glow and no seam. |
| `Flat` | Solid, a small radius, no sheen — a flat desktop toolkit. |
| `Liquid Glass` | Native AppKit glass for dialogs, menus and floating chrome on macOS 26 and later, with restrained borders, a card seam and a frosted fallback. |
| `Material` | A generous radius, a longer shadow, no sheen, and glow standing in for the ripple's resting state. |

A preset sets the *material* and the chrome decisions that go with it. It
deliberately does not touch the theme or the accent: both have a section of
their own on the same page, `Auto` is a choice somebody made about their whole
machine, and a material has no business overruling either.

**The renderer supports three translucency modes** for each arrangement.
For Frosted, `THICKEST_TINT` limits the fill so that the blur remains
visible even when the preset starts opaque. The
`every_preset_can_be_frosted` test checks this limit.

[`Material`]: ../heion-core/src/theme.rs

### Bases

`Appearance::base` sets whether `theme::resolve` adds an accent tint to
the window, surfaces, hovers and borders. Both bases start with the same
light and dark greys.

| Base | Light | Dark | Takes the accent |
| --- | --- | --- | --- |
| Basic | `#ebebeb` | `#1b1b1b` | No |
| Neutral, the default | `#ebebeb` | `#1b1b1b` | Yes |

Basic keeps the chrome plain. Neutral tints it using
`settings::ACCENT_STRENGTH`. In either case the accent still marks the
selected tab, switches and focus. `base::saved` reads Crisp and legacy
light/dark colour pairs as Neutral. Profiles that predate the base
selector and had the accent strength at zero open on Basic.

### Ink and grounds by day

Most accents are lights, too pale to be read on a pale page. Use
`Palette::accent` for fills and `Palette::accent_ink` for words, icons and
marks; at night they are the same colour. `Palette::ink_on` answers what to
write in on a fill.

A built-in page's ground in light is most of the way to `bg`, so that its
white cards stand out, and a backdrop Heion paints has a daytime version in
colours made from the accent. The Mac's glass takes whatever is behind the
window. In light mode, `frame::window_chrome_tint` lays some of `bg` over
the glass so dark ink stays legible. Basic uses more plain grey to compensate
for the absence of Neutral’s gradient.

### The light under the pointer

Every outline in the interface answers to one light, which follows the
pointer (`heion-core/src/rim.rs`). `Light::follow` steps it once a frame from
`ui::draw`, in the accent colour; the new tab page and first run only change
its colour. A surface near the pointer has its edge lit on the side that faces
it. `glass::paint`, the native glass in `overlay_glass`, and the shared
controls in `widgets.rs` do this for themselves, so a new card or field needs
nothing extra. `Glass::unlit` and `Surface::unlit` opt out. The light shines
only on the layer the pointer is over, and asks for another frame only while
something near it is changing.

### Glass and the backdrop

**Appearance → Base → Window material** controls the sidebar, page frame
and **Match window** backdrop (`NewTabBackground::Window`). The matching
page uses the chosen base. Without a system backdrop it stays opaque.
`newtab::page_palette` resolves this for New Tab, setup and the gallery.
Other scenes and pictures keep their own treatment. Reduce Transparency
forces opaque surfaces on macOS. Settings and its search index hide the
material choices when the system has no usable window backdrop. On Windows,
[the DWM request](WINDOWS-MATERIALS.md) determines availability.

The old Liquid Glass tile maps to **Match window** and keeps the saved
window material. The old Frosted and Plain tiles also map to
**Match window**. On macOS they select the more opaque material once.
Elsewhere they preserve the window material.

### Motion in the 0.3 preview

**Appearance → Motion → Animation speed** sets the timing for transitions.
In the Settings sidebar the selection, outline and keyboard focus travel
together. The inner highlight moves slightly ahead. With motion off the
selection moves immediately. System preferences can pause animations
without changing the saved speed.

**Animate wallpapers** controls backdrop motion separately. On a software
renderer, Fjord, Horizon and Wave use still pictures. Their scene clock
stops requesting frames after entry and pointer feedback settle. The
procedural gradients have their own clock. See [New Tab](ARCHITECTURE.md#the-new-tab-page).

## Beyond the material

`Appearance` also carries the handful of chrome decisions that are not about
what a surface is made of, because they belong to the same choice and the same
panel:

| Field | What it decides |
| --- | --- |
| `seam` | Where the chrome ends and the page begins: `Card`, `Frosted`, `EdgeToEdge`, `OneSurface`. See below. |
| `gap` | `CONTENT_MARGIN`, in points. Ignored once the seam closes it. |
| `candy` | How far the accent reaches into the chrome, measured against the 0.045 that shipped. Not a setting: see [Bases](#bases). |
| `workspace_accent` | Take the accent from the active workspace instead of one global choice. |
| `spine` | What a hidden sidebar leaves at the window's edge: nothing, tab ticks, or favicons. |
| `pill_progress` | Address field loading progress. |

Sidebar navigation shares the window controls’ centre line whenever the
buttons fit. With a narrower sidebar or wider window controls, the whole
row moves below them. This applies to every preset.

### The seam

**Appearance → Page frame** offers **Card** and **Edge to edge**.
Both upper corners meet the toolbar squarely in Edge to edge. The frame
outline and shadow follow the same corners. The renderer also retains
`Frosted` and `OneSurface` internally.

`theme::{content_margin, content_radius, content_corners, page_ground}` are
where it lands, and they replaced two compile-time constants that were a
snapshot of one material. Past `Seam::Card` the page stops painting a base and
lays down only `page_veil` at `MIN_VEIL`, so what shows through is the window's
own backdrop rather than a second grey that never quite agreed with the first.
At `OneSurface` the sidebar is drawn as `Surface::Menu` glass laid on the page,
and the page reaches back underneath it.

One limit worth knowing: that last step applies to the new tab page only. A web
page arrives as a blit into the rectangle the engine was given, and there is no
way to ask it to leave a margin down its left side, so over a web page the
sidebar sits beside the content exactly as it does one step earlier — in the
same place, so nothing jumps when the kind of page changes.

## What is not there yet

- **Only the ground is themeable.** An arrangement chooses the colour each
  palette starts from, but the steps up the ladder, the status colours and
  the inks are still fixed.
- **Some numbers are still literals.** `LIGHT_INK`/`DARK_INK`, the tint targets
  and the flip margin belong to the material and are constants in `theme.rs`.
- **Linux uses the portable renderer.** Window backdrops depend on
  AppKit on macOS or the system compositor on Windows 11.

## macOS-specific pieces

The docked sidebar uses AppKit’s `NSVisualEffectView.Material.sidebar` for
translucency and its active-window tint. Heion uses
AppKit’s regular glass for dialogs, menus, popovers, the revealed sidebar, and
the docked address field. Menus and dialogs use neutral tints for contrast on
busy pages. Each floating surface places egui’s controls inside an
`NSGlassEffectView` so AppKit samples the live page underneath. Egui handles
input, focus, and accessibility. Related glass views share an
`NSGlassEffectContainerView`. The renderer creates its capture buffer when a
surface opens and reuses the image while its contents stay the same. Settings
cards and page content use standard surfaces. Reduce Transparency and the Solid
setting use opaque surfaces.

**The window's own backdrop** is an `NSVisualEffectView` behind a transparent
framebuffer. The chrome paints a thin tint over it. That is why the chrome's
blur is the system's rather than ours, and why it is at full strength however
opaque the tint is.

On Macs with Liquid Glass, choose **Frosted** or **Liquid Glass**. Earlier
Macs offer **Solid** or **Glass**, using vibrancy for Glass. The window
keeps the same material when switching tabs.
The Grid backdrop uses the workspace accent for its cursor glow and follows
Reduce Motion and Animate wallpapers.

**The content card's corners are cut out of the framebuffer**, not painted
over. The page arrives as a square blit, so its corners have to be
rounded by something; anything painted over them has to be opaque, and the
chrome beside them is a thin tint over a backdrop the window server composites
outside our framebuffer — unreadable, unreproducible, unmatchable. So the
corners are erased instead, with an antialiased destination-out pass, and the
chrome is drawn back over the hole at its own tint. Same paint, same backdrop,
no seam.

All four are cut. The top two used to keep an opaque mask instead, on the
reasoning that what sits above the card is opaque toolbar furniture and an
opaque patch would therefore match it. It does not: with a translucent
material the chrome up there is the same thin tint as everywhere else, so the
mask read as a dark notch hugging the arc — visible on a web page, where the
card is a blit that needs masking, and never on `heion://settings` or the new
tab page, which round themselves and are never masked at all.

The window backdrop covers the whole frame, including the top and bottom
corners of the card.

On platforms without a system backdrop, plain rounded rectangles frame the
content card.

## Where to look

| File | What it holds |
| --- | --- |
| [`heion-core/src/theme.rs`](../heion-core/src/theme.rs) | `Appearance`, `Preset`, `Palette`, `Material`, `Surface`, `Tier`, `Edge`, `Seam`, `Spine`, `Translucency`, `Backdrop` |
| [`heion-core/src/glass.rs`](../heion-core/src/glass.rs) | `glass::shapes` — every surface is drawn here, the bevel included |
| [`src/ui/settings_page/appearance.rs`](../src/ui/settings_page/appearance.rs) | Appearance controls for theme, base, accent, Space colours, motion and page frame |
| [`src/backdrop.rs`](../src/backdrop.rs) | The framebuffer copy, and the per-corner erase |
| [`src/ui/`](../src/ui/) | The chrome; `ui/frame.rs` holds the card's frame and corner masks |

The unit tests in `theme.rs` and `glass.rs` are the contract: they pin the
class hierarchy, the radius tiers, the frost geometry, the tint arithmetic and
the text rule. If a theme change breaks one, read what it says before changing
it — several of them exist because the obvious answer was wrong.

Three of them are worth naming, because they are the ones a change to the
arrangement is most likely to break without meaning to:

- `the_classic_arrangement_resolves_to_what_shipped` pins `Preset::Heion` to
  the exact colours that shipped, for all ten accents in both themes, against a
  spelled-out copy of the old arithmetic rather than against a reference to it.
  The preset's *shape* moved in 0.5.0 — the seam, the spine and the
  motion switches all changed — and this is why that could be done without
  anybody's greys moving: `candy` is the only field the colours depend on.
- `every_preset_can_be_frosted` pins the Solid/Frosted control to doing
  something on every arrangement.
- `what_holds_something_is_at_least_as_round_as_what_it_holds` keeps each
  system's column of corners in order, so a field never ends up rounder than
  the menu it is in.
