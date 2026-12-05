# servo-gtk, vendored

Upstream: https://github.com/nacho/servo-gtk at
`c78c94079337803173fd40e69f5f7cd62347cac7` (2026-11-01). MPL-2.0, like Heion.

Only the Rust crate is here: `servo_gtk/`, `proto/`, `resources/` and
`build.rs`. The Meson build, C headers and examples are left out.

## Heion's changes

- Builds on the published `servo` crate (`=0.9.0`) instead of a Git
  revision, so Heion's `.cargo/config.toml` patch puts its Servo fork under it
  — the same engine the egui chrome runs. Embedder types come from `servo`'s
  re-exports instead of a second `servo-embedder-traits` dependency.
- The epoxy patch moved to Heion's root `Cargo.toml`, where Cargo reads it.
- `rlib` only.
- The runner keeps its engine data in `$SERVO_GTK_CONFIG_DIR` and its cache
  in `$SERVO_GTK_CACHE_DIR` when set, so Heion points both at the active
  profile, as the egui chrome does.
- Fork API: `Opts::storage_directory`/`cache_directory` instead of
  `config_dir`, `ResourceBytes` from the resource reader, and
  `LoadStatus::Stopped` reported as the end of a load.
- Key modifiers are sent as `keyboard_types::Modifiers` bits. Upstream sent
  GDK's modifier mask, which the runner then read as the other layout, so Ctrl
  arrived in the page as Alt.
- Adaptations to the fork's Servo API are marked `// Heion:`.

To update, copy the same paths from a newer upstream revision over these and
re-apply the list above.
