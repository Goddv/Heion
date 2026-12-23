# Heion on Linux

Heion on Linux is the same browser as on the Mac: the same egui interface,
the same in-process Servo built from the Heion fork (`docs/SERVO.md`), the
same profile on disk. What differs is what the desktop provides, and on Linux
Heion asks the desktop for it rather than imitating it. The code for that is
`src/freedesktop.rs` and `src/window_buttons.rs`.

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
D-Bus (`zbus`, already in the build for AccessKit). The portal is answered by
whatever the session runs, so one call shows GTK's dialog on GNOME and
Plasma's on KDE, and the same code works inside Flatpak.

| What | How |
| --- | --- |
| Light or dark | `org.freedesktop.appearance color-scheme`, followed live |
| Accent colour | `org.freedesktop.appearance accent-color`, as **Desktop accent** |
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

On Fedora or Ubuntu one line installs what is needed, prepares Servo and
builds `target/release/heion`:

```sh
curl -fsSL https://raw.githubusercontent.com/Goddv/Heion/heion/linux/scripts/build-linux.sh | bash
```

From a checkout, `./scripts/build-linux.sh` does the same, and
`HEION_RUN=1 ./scripts/build-linux.sh` starts Heion when it finishes.
`scripts/package-linux.sh` and the AppImage and Flatpak scripts package it.

## Not on Linux

The Mac's Liquid Glass and window vibrancy are AppKit's; on Linux the chrome
uses Heion's own frosted material instead. Image Playground, the Sparkle
updater and the macOS appearance shortcuts are macOS only. A compositor that
draws no shadow for undecorated windows, GNOME's among them, shows Heion's
window without one.
