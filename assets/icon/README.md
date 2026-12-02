# Heion app icon

Refraction forms an H with two glass rails and a frosted bridge. The
[Icon Composer document](Heion.icon) contains editable layers and separate
white and midnight backgrounds for the Default and Dark appearances.

Export both renditions with Icon Composer's `ictool` at the same scale, so the
icon keeps its size when Heion switches between light and dark:

```sh
ictool=/Applications/Icon\ Composer.app/Contents/Executables/ictool
$ictool assets/icon/Heion.icon --export-image --output-file /tmp/light.png \
    --platform macOS --rendition Default --width 928 --height 928 --scale 1
$ictool assets/icon/Heion.icon --export-image --output-file /tmp/dark.png \
    --platform macOS --rendition Dark --width 464 --height 464 --scale 1
sips --padToHeightWidth 1024 1024 /tmp/light.png --out assets/icon/heion-1024.png
sips --padToHeightWidth 512 512 /tmp/dark.png --out assets/icon/heion-macos-dark-512.png
```

Run `./scripts/make-icons.py` to update the launcher PNGs and Windows ICO. The
macOS bundler compiles both appearances into the asset catalog and provides a
default ICNS as a fallback. Heion shows the dark icon in the Dock and in its own
pages whenever it is dark, unless a different macOS icon style is selected.

The [scalable light icon](heion-icon-default.svg) is used by Linux launchers.
