# Working on Heion

- Keep the repository root checked out on `main`.
- For work on a branch, create its Git worktree inside the repository's
  ignored `.branches/` directory. Run worktree commands from the repository
  root and do branch work in that worktree.
- After verifying completed work, merge it into `main` and remove the merged
  branch and its worktree. Check for unmerged changes before removal.
- Keep one shared Cargo target directory at the repository root's `target/`.
  When building from a worktree, set `CARGO_TARGET_DIR` to that absolute path.
- Start engine work and builds from the latest Servo upstream `main` and the
  latest Heion Servo fork `main`. Backport or adapt patches to that revision
  as needed.

```sh
git worktree add -b heion/short-description .branches/short-description main
```

## In-browser changelogs

- Whenever Heion is updated, present the changelog in `heion://updates` as
  an interactive page. Follow the [working example](docs/changelog-example.html)
  for the gradient, Heion header, large headline, rounded feature preview,
  primary action in the active accent colour and numbered links that stack
  on narrow screens. Follow Heion’s light or dark appearance throughout.
  Use the platform control radius for the button, hover outline and keyboard
  focus ring.
- Show the version and what changed in plain language. Let people try the
  featured change and open relevant demos or settings from the page. Verify
  the actions in Heion with both keyboard and pointer.
- Keep the technical record in `CHANGELOG.md` and the plain-text summary in
  `RELEASE_NOTES.md` in sync. Bundle the page's assets so it works after
  installation without a development server or a checkout.
