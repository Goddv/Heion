# Native Fluent materials on Windows

## Heion 0.3

On Windows 11 22H2 or later, Heion requests a Desktop Window Manager
backdrop. Choose **Mica** or **Acrylic** under **Settings › Appearance ›
Base › Window material**. This works with the sidebar docked or hidden.
See [the material switch](#the-material-switch).

[`windows_backdrop.rs`](../src/windows_backdrop.rs) requests the system
material and extends the frame before ANGLE creates the window surface.
Heion keeps the redirection bitmap. ANGLE may omit DirectComposition when
given an external D3D11 device. Windows can still show Mica and Acrylic
through the regular alpha surface. If DWM rejects the frame extension or
material, the window stays opaque and Settings and search omit the
material choices. Set `HEION_MICA=0` before launch to compare the opaque
fallback. [The smoke checklist](TESTING.md#material) covers both paths.

### Preview results

In the 29 December 2026 Windows 11 Parallels test, switching between Mica
and Acrylic changed the sidebar in light and dark mode. DWM reported
`DWMSBT_MAINWINDOW` (2) and `DWMSBT_TRANSIENTWINDOW` (3) respectively.
**Match window** used the selected base. The Updates preview switched
between sunrise and night. See [platform validation](PARITY.md#platform-validation)
for the scope of these tests.

The [animation preference](../src/windows_backdrop.rs) comes from
`SPI_GETCLIENTAREAANIMATION`, independently of the DWM material. Disabling
Windows animation effects preserves Heion’s saved animation speed.

## Original design and test plan

The following notes describe the starting point and the proposed phases.
The code above is the reference for current support. Individual Acrylic
surfaces in later phases remain design proposals.

### Starting point

- **Window.** winit 0.30, undecorated, with the undecorated shadow and
  `CornerPreference::Round` (`events.rs`). It is created opaque.
- **Rendering.** Servo's `WindowRenderingContext` draws through surfman's
  ANGLE backend: OpenGL ES on EGL, translated to Direct3D 11. egui shares that
  context, composites into a private colour target and presents. The frame is
  already cleared to alpha 0, and Servo already asks for an alpha channel
  (`ContextAttributeFlags::ALPHA` in `components/shared/paint/rendering_context.rs`).
- **Where the alpha is lost.** surfman creates the window surface with no
  attributes (`surfman-0.14.0/src/angle/device.rs`, `create_window_surface`:
  `let attributes = [egl::NONE as EGLint]`). ANGLE then makes a swap chain with
  `CreateSwapChainForHwnd`, whose alpha Windows ignores. Whatever the chrome
  draws, the window is opaque.
- **Chrome.** On Windows `translucent_window` is `false` and `NativeGlass`
  stays at its defaults, so the card corners are masked rather than cut and
  every surface uses Heion's own material. Menus and cards over a page already
  frost against a blurred copy of it (`backdrop.rs`).

## Can Heion render with Direct3D 12?

Not the page or the chrome, and it would not help the materials:

- **The page.** It is painted by WebRender, Servo's renderer, which speaks
  OpenGL only. On Windows that OpenGL is ANGLE, and ANGLE translates to
  Direct3D 11, Direct3D 9 or Vulkan. It has no Direct3D 12 backend; Chromium's
  ANGLE uses D3D11 on Windows for the same reason. Moving WebRender off OpenGL
  (a wgpu port) is a large upstream Servo project, not something Heion can do
  on its own.
- **WebGPU.** Content already runs on Direct3D 12 (`gpu::webgpu_backend` asks
  wgpu for `dx12`).
- **Materials.** Mica and Acrylic are drawn by the Desktop Window Manager under
  the window. What decides whether they show is whether the swap chain has
  premultiplied alpha and is presented through DirectComposition. Direct3D 11
  does that exactly as well as 12, and is what Chromium and Edge use for the
  same effect.

An ANGLE Vulkan backend exists upstream, but mozangle builds D3D11 only, and
Vulkan cannot present through DirectComposition at all. D3D11 through ANGLE is
the right path.

## The material switch

Windows' two materials stand where the Mac's do: **Mica is Frosted, and
Acrylic is Liquid Glass.** A window with a system backdrop takes the Mac's
Liquid Glass preset (`settings::use_platform_material`), so every path the Mac
takes for its material, Windows takes too, in its own:

| Mac | Windows 11 |
| --- | --- |
| Liquid Glass behind the window | Acrylic, `DWMSBT_TRANSIENTWINDOW` |
| The frosted material behind the window | Mica, `DWMSBT_MAINWINDOW` |
| Solid, opaque | No system backdrop |
| Liquid Glass for floating surfaces (the address bar, the floating sidebar, menus) | The window's own Mica or Acrylic, shown through a hole cut in the frame under each surface, with a hairline edge |

With a system backdrop, **Appearance › Base › Window material** offers
two choices.

| | `SidebarMaterial::Solid` | `SidebarMaterial::Glass` |
| --- | --- | --- |
| macOS 26 and later | **Frosted**: the system's frosted material, with more of Heion's colour on it | **Liquid Glass** |
| macOS 15 | **Solid**: opaque | **Glass**: the frosted material |
| Windows 11 with an accepted DWM backdrop | **Mica** | **Acrylic** |

The `sidebar_material` key stores the same enum across platforms.
**Home & New Tab › Backdrop › Static › Match window** uses that material
and the selected base. Windows keeps its saved material when loading
older New Tab glass choices. With no system backdrop, the selector is
hidden and the matching page is opaque.

## Acrylic everywhere else

The original proposal considered Acrylic for every floating surface.

- **Over the chrome** (a menu from the sidebar, a card over it): the window's
  own backdrop is under it. With Acrylic chosen it is Acrylic already. With
  Mica chosen, Phase 3's host backdrop visuals put Acrylic under each such
  surface, as `update_address` does on the Mac.
- **Over the page** (menus, popovers, the downloads and favourites cards): the
  desktop is not behind them; the page is. No system brush can sample Heion's
  own page, so these keep `backdrop.rs`'s blurred copy of it, drawn to Fluent's
  Acrylic recipe on Windows: the blur, a luminosity layer, the tint at
  Fluent's opacities, and 2% noise. That recipe is Acrylic; only the sampler is
  Heion's.

## How macOS does it, and what maps across

| macOS | Windows 11 |
| --- | --- |
| Transparent `NSWindow`, surfman layer marked non-opaque | ANGLE surface on DirectComposition with premultiplied alpha, over the window's own redirection bitmap |
| `NSVisualEffectView` behind the whole window (`vibrancy::install`) | DWM system backdrop: `DWMSBT_MAINWINDOW` (Mica) or `DWMSBT_TRANSIENTWINDOW` (Acrylic), from the switch |
| Effect views under the sidebar and the address pill, moved every frame from `NativeGlass` | Windows.UI.Composition sprite visuals with a host backdrop brush, under the ANGLE visual, moved from the same rects (Phase 3) |
| `overlay_glass` child windows for popovers | Keep Heion's `backdrop.rs` frost over the page; only content beyond the window would need its own Acrylic popup |
| `NSAppearance` follows Heion's theme | `DWMWA_USE_IMMERSIVE_DARK_MODE` (winit's `set_theme`) |
| Reduce transparency | `HKCU\...\Themes\Personalize\EnableTransparency` = 0, plus Battery Saver, where DWM draws a solid colour |

## Phase 0: spike in the VM (a day)

Prove that the window can show the desktop through its pixels before building
anything around it.

The prototype enabled Mica with `HEION_MICA=1`. Heion 0.3 requests a
backdrop by default on supported builds. The [preview results](#preview-results)
cover live switching. Resize and maximise still need separate checks.

The first try also created the window without a redirection bitmap
(`with_no_redirection_bitmap`), as composition-only apps do. Then nothing
Heion drew reached the screen, with DirectComposition or without: the window
was the bare backdrop. Leaving each part out in turn showed that flag was the
one; with the bitmap kept, the composition visual draws over it and the
backdrop shows through the chrome.

The prototype involved three changes.

1. Patch surfman's `create_window_surface` on Windows to pass
   `EGL_DIRECT_COMPOSITION_ANGLE (0x33A5) = EGL_TRUE`. The mozangle in this
   build has the path (`NativeWindow11Win32.cpp`: `DCompositionCreateDevice`,
   `CreateSwapChainForComposition` with `DXGI_ALPHA_MODE_PREMULTIPLIED` when the
   config has alpha).
2. Create the window with `with_system_backdrop(BackdropType::MainWindow)`
   (winit 0.30), keeping its redirection bitmap, and
   extend the frame into the whole client area with
   `DwmExtendFrameIntoClientArea(-1)`.
3. Behind a debug environment variable, make the sidebar fill transparent.

**Done when:** Mica shows through the sidebar in a Windows 11 VM, resizing
and maximising neither flicker nor leave black, and the page stays opaque.
Check alpha is premultiplied end to end (egui's output is, and the composition
blit must keep it): a straight-alpha frame shows as bright fringes on text.

**Know about VMs:** DWM turns transparency off on the basic display adapter.
Parallels needs its DirectX 11 graphics, VMware 3D acceleration, and a
Windows 11 22H2 or later guest.

## Phase 1: the engine side (a few days)

Make the surfman change permanent, without forking more than needed.

- **Upstream first.** Offer servo/surfman a way to ask for a
  composition surface, such as a `NativeWidget` flag on Windows. Servo's
  `WindowRenderingContext` would then pass it through.
- **Until it lands:** carry the patch in the Goddv/servo fork's tree (or a
  Goddv/surfman fork via `[patch.crates-io]`, which is fine to apply on every
  platform because the code is `cfg(windows)`). Add it to
  `scripts/prepare-servo.sh`'s inputs so CI and `vm-build.ps1` build it the
  same way. Engine changes go to the fork over SSH, never force-pushed.
- **Fallback.** If DirectComposition is unavailable or the surface cannot be
  created, use today's opaque surface. Heion must still start.

## Phase 2: Mica window (about a week)

A new `src/windows_backdrop.rs`, `cfg(target_os = "windows")`, shaped like
`vibrancy.rs` so `events.rs` and `redraw.rs` stay one code path:

- `install(&Window) -> Option<WindowsBackdrop>`: needs build 22621 or later
  (`DWMWA_SYSTEMBACKDROP_TYPE` arrived in 22H2). Sets the backdrop, extends
  the frame and sets dark mode. Returns `None` on Windows 10 and on failure, so
  `translucent_window` stays `false` there and nothing changes.
- `update(theme, reduce_transparency)`: dark mode follows Heion's theme rather
  than the system's, as on the Mac.
- `events.rs`: `translucent_window = backdrop.is_some()` on Windows too. The
  card's corners are then cut rather than masked (`Corners::Cut`) and show
  Mica, as they show glass on the Mac.
- `redraw.rs`: on Windows, fill `NativeGlass.vibrancy_available` and
  `window_backdrop` from the backdrop and the setting, so `uses_native_sidebar`,
  `window_chrome_tint` and the new tab's backdrop take the native path. The
  `cfg(target_os = "macos")` blocks that compute these become
  `cfg(any(macos, windows))` where the logic is the same.

`settings::use_platform_material` selects the native preset when a system
backdrop is available. `SidebarMaterial::label` supplies the Windows names
in **Appearance › Base**. The opaque fallback uses `use_shipped_material`.

**Palette.** The Mac's Liquid Glass fills are tuned against
`NSVisualEffectView`. Over Mica, Fluent's layering uses low-alpha fills:

| Fluent token | Dark | Light |
| --- | --- | --- |
| Layer | white at about 3% | white at about 50% |
| Card | white at about 5% | white at about 70% |
| Control | white at about 6% | white at about 70% |
| Stroke | white at about 8% | black at about 6% |

Add a Windows branch where the palette resolves `LiquidGlass`
(`heion-core/src/theme.rs`), pinned by a test as the Mac's colours are.

**Accent and fonts.** Read the system accent from
`HKCU\Software\Microsoft\Windows\DWM\AccentColor` and give it to
`theme::set_system_accent`, as `freedesktop` does on Linux. Re-read it when
winit reports a theme change. Prefer Segoe UI Variable for the chrome where
installed.

**Transparency off.** Read `EnableTransparency`. When it is 0, set
`reduce_transparency`, which already makes the palette solid on the Mac.
Battery Saver needs nothing: DWM draws the backdrop's solid fallback, and the
low-alpha fills stay legible on it.

**Done when** the TESTING.md items below pass in a VM and on real hardware.

## Phase 3: Acrylic under the sidebar and the pill (one to two weeks, a spike first)

DWM gives a window one backdrop. For Acrylic under particular surfaces, as
`update_sidebar` and `update_address` do on the Mac, use Windows.UI.Composition
from Win32:

1. `CreateDispatcherQueueController`, a `Compositor`, and
   `ICompositorDesktopInterop::CreateDesktopWindowTarget(hwnd, isTopmost:
   false)`. ANGLE's DirectComposition target is topmost, so this tree sits under
   Heion's pixels.
2. A `SpriteVisual` per surface, filled from `Compositor::CreateHostBackdropBrush`
   (the blurred desktop behind the window) and tinted with a colour brush:
   Fluent's Acrylic recipe without Win2D effects.
3. `WindowsBackdrop::update_sidebar(Option<Rect>, zoom)` and
   `update_address(Option<(Rect, f32)>, zoom)` with the Mac's signatures. Each
   frame the `native_geometry` block in `redraw.rs` moves and clips the
   visuals, with the corner radius from `NativeGlass.address`.

**The spike settles:**
- whether a WinRT desktop target and ANGLE's DirectComposition target on one
  window stack as expected;
- whether `HostBackdropBrush` works under Mica (otherwise use Acrylic, not
  Mica, as the window backdrop);
- the cost of resizing.

If stacking fails, the fallback is to stay with Phase 2: Mica plus Fluent
fills already reads as native.

New dependency: the `windows` crate with `UI_Composition`,
`UI_Composition_Desktop`, `Win32_System_WinRT_Composition`,
`Win32_Graphics_Dwm` and `System` features, Windows target only.

**Menus and cards over the page keep `backdrop.rs`.** A host backdrop brush
samples the desktop, not Heion's own page, so it cannot frost a menu against
the web page under it. The existing blurred copy of the page is the right
material there. Only a menu that leaves the window would need its own Acrylic
window (`DWMSBT_TRANSIENTWINDOW`), and Heion has none today.

## Phase 3b: Acrylic over the page (a few days)

Give `backdrop.rs`'s frost Fluent's Acrylic recipe on Windows, so a menu over
the page reads as the same material as one over the chrome: luminosity layer,
tint opacities from the Fluent tokens, and a 2% noise texture. Pinned by a
palette test like the Mac's.

## Phase 4: Fluent finish (optional, each small)

- **Snap Layouts:** answer `WM_NCHITTEST` with `HTMAXBUTTON` over Heion's
  maximise button (`window_buttons.rs`), so hovering it opens the Snap flyout.
  This needs a window procedure subclass, since winit does not expose one.
- **Caption buttons:** draw them with Segoe Fluent Icons glyphs, sized and
  coloured like the system's (46 by 32 px, red close on hover).
- **Window border:** `DWMWA_BORDER_COLOR` follows the accent when the system
  setting asks for it.

## Remaining checks

- [ ] Windows 11: Mica shows through the sidebar and the window's rounded
      corners; the page stays opaque; text in the sidebar has no fringes.
- [ ] Resize, maximise, snap and restore: no black frames or flashes.
- [ ] Heion's light and dark themes switch Mica's tint, whatever the system's
      theme is.
- [ ] Settings › Personalisation › Colours › Transparency effects off: the
      chrome turns solid without a restart.
- [ ] Battery Saver: solid backdrop, still legible.
- [ ] On Windows 10 and a VM without GPU acceleration, check the opaque
      fallback, the material picker and readability on both bases.
- [ ] Phase 3: Acrylic follows the sidebar while it slides and the pill while
      it moves, with matching corners.

## Files touched

| Phase | Files |
| --- | --- |
| 1 | surfman's `angle/device.rs` (fork or upstream), `scripts/prepare-servo.sh` inputs, `Cargo.toml` `[patch]` if needed |
| 2 | new `src/windows_backdrop.rs`; `src/events.rs`; `src/redraw.rs`; `src/settings.rs` (`SidebarMaterial`, `use_shipped_material`); `heion-core/src/theme.rs` (labels, palette branch); `src/main.rs`; locales for "Mica" |
| 3 | `src/windows_backdrop.rs`; `src/redraw.rs` (`native_geometry`); `Cargo.toml` (`windows` features) |
| 4 | `src/window_buttons.rs`; `src/events.rs` |
