# Heion on Linux

Linux uses the same egui interface and in-process [Servo engine](SERVO.md)
as macOS and Windows. The desktop integration lives in
[`freedesktop.rs`](../src/freedesktop.rs) and
[`window_buttons.rs`](../src/window_buttons.rs).

## Appearance in Heion 0.3

In **Settings → Appearance → Base**, **Basic** keeps the window plain and
**Neutral** adds a hint of the accent. Choose **Match window** in
[Home & New Tab](SETTINGS.md#match-new-tab-to-the-window) to use that base
on new tabs. Linux draws an opaque window and omits the native material
selector. Controls can still blur content inside the window.

On software renderers such as Mesa llvmpipe, Fjord, Horizon and Wave
settle on still pictures. Aurora, Tidelight and Afterglow can still move.
The [platform checks](PARITY.md#platform-validation) covered X11 and Wayland
on Ubuntu 24.04 with software rendering.

## Wayland

winit makes Heion a Wayland client whenever `WAYLAND_DISPLAY` is set, and an
X11 client otherwise. On Wayland it uses the compositor's fractional scaling,
`text-input-v3` for input methods and the Wayland clipboard; Servo renders
through EGL on the same surface.

The window's application id is `io.github.Goddv.Heion` (the X11 class too), the
name of the desktop file in `assets/linux`. That is how a compositor finds
Heion's name and icon for the dock, the window switcher and notifications.

Heion asks for no title bar. The sidebar runs to the top of the window, as
it does on the Mac, and `window_buttons` draws the window's buttons where the
Mac shows its traffic lights. Which buttons, and in what order, follows the
desktop's `button-layout`, GNOME's setting, where the portal publishes it.
Where it does not, GNOME gets a close button and every other desktop gets
minimise, maximise and close.

The buttons never cover a website. They stand in the window's top row, 40
points of its own material level with the sidebar's buttons, and a website
starts below it whatever the layout and page frame (`ui::WINDOW_ROW`). With
the buttons on the left a docked sidebar takes them in, and the page has that
height back. Windows has the same row.

With no title bar the window also has no frame from the desktop, so Heion
keeps one itself: the outermost six points of the window resize it, and the
compositor does the resizing. Dragging the sidebar's empty space moves the
window, a double click maximises it and a right click opens the desktop's
window menu.

To try X11 on a Wayland session: `env -u WAYLAND_DISPLAY heion`.

## What comes from the desktop

Nearly all of it goes through
[xdg-desktop-portal](https://flatpak.github.io/xdg-desktop-portal/) over
D-Bus (`zbus`, already in the build for Servo). The portal is answered by
whatever the session runs, so one call shows GTK's dialog on GNOME and
Plasma's on KDE, and the same code works inside Flatpak.

| What | How |
| --- | --- |
| Light or dark | `org.freedesktop.appearance color-scheme`, followed live |
| Accent colour | `org.freedesktop.appearance accent-color`, as **Desktop accent** |
| Reduced motion | The portal’s `reduced-motion` preference, falling back to GNOME’s `enable-animations` or Plasma’s `AnimationDurationFactor` |
| Interface font | GNOME's `font-name` or Plasma's `font`, resolved by fontconfig |
| Window buttons | `org.gnome.desktop.wm.preferences button-layout` |
| Open and choose files | the FileChooser portal; zenity or kdialog without one |
| Revealing a download | `org.freedesktop.FileManager1.ShowItems`, else its folder |
| Notifications | `org.freedesktop.Notifications`, while Heion is in the background; clicking one shows its tab |
| Saved logins | the Secret Service through `secret-tool`: GNOME Keyring or KWallet |

Portal calls that wait on the user run on threads of their own and come
back to the event loop as `WakerEvent::Desktop`, so a file chooser never
stops the window. Changes to the desktop's settings arrive the same way and
crossfade the chrome to the new colours.

## Building

From a Heion checkout on Fedora, Debian or Ubuntu, run the following to
install dependencies, prepare Servo and build the browser with streaming
media and engine downloads.

```sh
HEION_FEATURES=engine-downloads,media-source ./scripts/build-linux.sh
```

Add `HEION_RUN=1` to start the browser after the build.
See [Packaging](PACKAGING.md#linux) for distribution formats and
[Linux updates](UPDATES.md#linux-updates) for the update path each uses.

## Window edges

On Wayland, Heion [draws the shadow](../src/window_shadow.rs) around its
rounded window. The shadow accepts no pointer input. On X11 the window
is square and the window manager controls its shadow.

## Platform differences

Image Playground and Apple aerials are macOS features. Linux uses its own
signed update feed.
