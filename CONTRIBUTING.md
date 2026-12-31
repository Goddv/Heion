# Contributing to Heion

Thanks for looking! Heion is a small project, and there is plenty to do that
does not need deep knowledge of browsers: translations, testing on your
system, packaging, docs and small interface fixes all help.

Please follow the [code of conduct](CODE_OF_CONDUCT.md). Report security
problems privately, as described in [SECURITY.md](SECURITY.md).

## Ways to help

- **Translate the interface.** Partial translations are welcome, because
  missing messages fall back to English. Start with the
  [translation guide](docs/TRANSLATING.md) and say which language you are taking
  on in the [translators discussion](https://github.com/Goddv/Heion/discussions/18).
  Translation pull requests need no Rust changes.
- **Test on your system** and report what breaks, especially on Linux desktops
  and Windows. The [smoke checklist](docs/TESTING.md) lists what to try.
- **Pick an item from the [roadmap](docs/TODO.md).** Issues labelled
  [good first issue](https://github.com/Goddv/Heion/labels/good%20first%20issue)
  are a gentle start.
- **Help maintain a platform.** Heion is looking for a
  [Linux maintainer](https://github.com/Goddv/Heion/discussions/16) and a
  [Windows maintainer](https://github.com/Goddv/Heion/discussions/17), and for
  help with [testing, design, docs and packaging](https://github.com/Goddv/Heion/discussions/19).

Questions and ideas go in [Discussions](https://github.com/Goddv/Heion/discussions).

## Getting set up

1. Install Rust with [rustup](https://rustup.rs). The pinned toolchain in
   `rust-toolchain.toml` installs itself on the first build.
2. Prepare the Servo checkout as described in [docs/SERVO.md](docs/SERVO.md).
   On Ubuntu or Fedora, `./scripts/build-linux.sh` does this and installs the
   system packages too.
3. Build and run in Bash (Git Bash on Windows).

   ```bash
   source scripts/lib/common.sh
   HEION_SERVO_CHECKOUT="$(scripts/prepare-servo.sh)"
   heion_cargo build --profile dev-fast --features engine-downloads
   if [[ ${OS:-} == Windows_NT ]]; then
       triple="$(rustc --print host-tuple)"
       RUSTFLAGS="-C target-feature=+crt-static" heion_cargo build --locked --profile dev-fast \
           -p heion-extension-host --bin heion-extension-host --target "$triple"
       cp "$(heion_target_dir)/$triple/dev-fast/heion-extension-host.exe" "$(heion_target_dir)/dev-fast/"
   fi
   "$(heion_binary_path dev-fast)"
   ```

On Windows, rebuild both executables after changing the extension runtime.
Use the same profile and target for both. Keep them together and try
[an extension popup](docs/TESTING.md#extensions-in-heion-032).

The first build compiles the Servo engine and takes about an hour. After that,
changes to the interface rebuild in seconds.

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) before a larger change.
The way the interface and the engine share one graphics context is the one
genuinely surprising thing in the codebase.

## Before you open a pull request

Run what CI runs. It takes under a minute, because `heion-core` holds the
engine-independent half of the browser and does not need Servo:

```bash
cargo fmt --all --check
cargo clippy -p heion-core --all-targets --locked -- -D warnings
cargo test -p heion-core
```

With the engine built, also lint the whole browser:

```bash
cargo clippy --all-targets -- -D warnings
```

CI also runs `cargo deny` for advisories and licences, `shellcheck -x` on the
scripts and `actionlint` on the workflows. Then walk the parts of
[docs/TESTING.md](docs/TESTING.md) your change touches, and say in the pull
request which ones you tried and on which system. The pull request template
has a short checklist.

## How the code is organised

- **The interface in `src/ui/` never touches the engine.** If it needs the
  engine to do something, it returns a `UiAction` instead. (It does update
  settings and browser state in place; see "State and events" in
  [ARCHITECTURE.md](docs/ARCHITECTURE.md).)
- **Colours come from the `Palette`.** No literal colours outside
  `heion-core/src/theme.rs`.
- **Pure logic goes in `heion-core`.** Anything that is arithmetic, colour,
  text, bytes or files rather than engine or window belongs there, with a unit
  test that runs on every pull request.
- **Every user-facing string is translatable.** Add it to
  `heion-core/locales/en-US.ftl` and, if you can, the other catalogues.
- **New dependencies need a reason** in the pull request description. The
  engine is already large; the rest should stay small.
- **Document interface changes.** If you move a control, update the
  [Settings guide](docs/SETTINGS.md), its search terms and the relevant
  [smoke tests](docs/TESTING.md).
- **Write the changelog.** Record changes under “Unreleased” in
  `CHANGELOG.md` and describe the user-facing changes in plain language in
  `RELEASE_NOTES.md`. Update the interactive page at `heion://updates`,
  following the [example](docs/changelog-example.html). Test it in both
  themes with a pointer and keyboard, including offline after installation.
  Keep the [website tour](docs/index.html#whats-new), README and GitHub
  release preview in sync. Use captures from a test profile and link to
  the matching demo. Run `python3 scripts/test_stage_website.py` to check
  the links, assets and download targets.

## Engine bugs

If a *page* renders wrongly, it is usually the Servo engine rather than
Heion. Try the page in `servoshell` from a Servo checkout. If it goes wrong
there too, report it to [servo/servo](https://github.com/servo/servo/issues).
Servo does not accept AI-generated contributions.

Changes Heion needs from the engine are carried on
[Heion's Servo fork](https://github.com/Goddv/servo) and listed in
[docs/SERVO.md](docs/SERVO.md).

## Licence

By contributing, you agree that your work is licensed under the
[Mozilla Public License 2.0](LICENSE), like the rest of Heion.
