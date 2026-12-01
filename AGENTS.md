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
