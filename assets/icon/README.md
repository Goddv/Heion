# Heion app icon

Refraction is two glass towers side by side. The
[Icon Composer document](Heion.icon) contains editable layers and separate
white and midnight backgrounds for the Default and Dark appearances.

Export both renditions with Icon Composer’s `ictool` at the same scale for
in-browser artwork. The macOS packaging step sets the Dock margins.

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
macOS bundler compiles both appearances into the asset catalog. It runs
`scripts/make-icns.sh` to build the default fallback and the dark Dock icon.
The script uses the 928 and 464 pixel exports above. Update the source sizes
there if the artwork margins change.

The two ICNS files have the same transparent border at each size as the
layered icon. The tile occupies 52 of 64 pixels, 104 of 128 and 412 of 512.
Check the running icon against Finder when switching between light and dark.
With a custom macOS icon style selected, the system controls the appearance.

The [scalable light icon](heion-icon-default.svg) is used by Linux launchers.
