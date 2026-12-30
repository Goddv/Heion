# Bundled filter lists

[The EasyList authors](https://easylist.to/) maintain
[EasyList](https://easylist.to/easylist/easylist.txt) and
[EasyPrivacy](https://easylist.to/easylist/easyprivacy.txt).
The [upstream repository](https://github.com/easylist/easylist) offers
[dual licensing](https://easylist.to/pages/licence.html) under
[Creative Commons Attribution-ShareAlike 3.0 Unported](https://creativecommons.org/licenses/by-sa/3.0/)
or later, or [GNU GPL version 3](https://www.gnu.org/licenses/gpl-3.0.html)
or later. Heion distributes the lists under CC BY-SA 3.0. The same attribution
and terms apply to the compiled filter data. See [the notices shipped with
Heion](../../THIRD_PARTY_NOTICES.md).

These gzip files preserve the downloaded text byte for byte. At build time,
[`build.rs`](../../build.rs) decompresses both lists and uses the `adblock`
crate to compile them into a single ruleset. All tabs share it. No network
access is needed to compile the lists or use them at runtime.

## Snapshots

Versions and commit IDs come from each list's header. SHA-256 covers the
uncompressed text, so different gzip implementations can verify the same input.

| List | Version | Upstream commit | SHA-256 |
| --- | --- | --- | --- |
| EasyList | 202612300811 | `c9b30e45e8632ac8fe3f9e426d5b5260636c8dc0` | `dbece74998e418d9173a4b43543ad218fe188c48b40a2c1f4c4b065cc21a426d` |
| EasyPrivacy | 202612300818 | `42bb63168a35f2b9ece18f4c5f1bdc87f7b31013` | `e2f526c8d2294ec8044f3cf8b03ad1e3bae22d97471e25d0ab475a480d4417fe` |

## Refresh both snapshots

Run this in Bash from the checkout root. It downloads both files before
replacing either, checks their headers and omits local filenames and timestamps
from the gzip headers.

```bash
(
  set -euo pipefail
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  for list in easylist easyprivacy; do
    file="$tmp/$list.txt"
    curl -fsSL "https://easylist.to/easylist/$list.txt" -o "$file"
    grep -q '^\[Adblock Plus ' "$file"
    grep -iq "^! Title: $list$" "$file"
    sed -n '1,6p' "$file"
    shasum -a 256 "$file"
    gzip -n -9 -c "$file" > "$file.gz"
  done
  cp "$tmp"/*.txt.gz assets/filter-lists/
)
```

Check the headers and update the table above in the same change. Review the
upstream licence and attribution in `THIRD_PARTY_NOTICES.md` before shipping.
Run `cargo test --locked blocking::tests` with the project's usual build
environment, then check an ordinary page, a blocked request and a site exception
in Heion.
