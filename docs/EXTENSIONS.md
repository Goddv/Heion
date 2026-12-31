# Extensions in Heion

Heion can import a limited set of Manifest V2 and V3 extensions from local
folders. The development build also installs compatible items from Chrome Web
Store and Firefox Add-ons listings. A style can change how a site looks.
A Manifest V3 rule can block requests to a specified host. Both can hide
important information or break a page, so choose extensions you trust.

## Install from a store

1. In a regular Space, open the puzzle menu beside the address bar.
   Choose [Chrome Web Store](https://chromewebstore.google.com/) or
   [Firefox Add-ons](https://addons.mozilla.org/firefox/extensions/).
2. Open an extension’s listing. Choose **Install in Heion** beside the
   address bar or in the puzzle menu. The store’s own install button
   belongs to its original browser. Heion only offers installation on
   the actual listing, after any redirects or consent screens.
3. Review the requested sites in the panel. Imports start disabled.
   Enable the extension and reload the target page. Disable it and
   reload to undo the changes.
4. To update an extension, remove the local copy, install it again and
   review its permissions. The installed entry links to its listing.

**Settings → Websites → Extensions** also has direct **Install** buttons
for two third-party examples. Select a name to review its listing first.
Use **Or use a store link** if you already have a link.

Heion connects to the selected store only when you request it. Installation
does not send your browsing cookies. For Chrome, Heion verifies the
[CRX3 package](https://chromium.googlesource.com/chromium/src/+/main/components/crx_file/crx3.proto)
against the extension ID and the store’s production publisher key. For
Firefox, Heion checks the downloaded XPI’s size and SHA-256 against the
[public Mozilla listing](https://mozilla.github.io/addons-server/topics/api/addons.html)
over HTTPS. This check relies on Mozilla’s API. It does not validate Mozilla’s
internal XPI signature independently.

Packages are limited to 12 MiB and 1,024 entries. Heion reads only referenced
files in memory. The same manifest, path, style and rule checks apply to
folders and store downloads. Store metadata never authorises new sites.
Extensions that need scripts or browser APIs cannot run. A rejected
package leaves no partial installation.

## Use the toolbar

Open **Extensions** just after the address bar. You can turn an extension
on or off and pin it independently. Pinning a disabled extension keeps
it off. Open a pin to see that extension’s controls. In a narrow window
the full list stays in the menu. Pins are saved with the profile and
hidden in private Spaces.

Heion reads `action` (V3) or `browser_action` (V2). A local `default_popup`
can supply headings, text, dividers, expandable sections and HTTPS links.
Heion draws those elements in its own theme. It does not execute scripts,
load external assets or submit forms. A title and PNG icon are optional.
An extension without a popup still has Heion’s pin and enable controls.

Try the [sample folder](../tests/extensions/reader) with **Load unpacked…**.
Pin **Room to read**, enable it, open the pin and expand **About this style**.
Follow **Read an example** to see the style on example.com.

## Try a reader style

1. Create a folder containing the two files below.
2. Open **Settings → Websites → Extensions → Load unpacked…** and choose the
   folder containing `manifest.json`.
3. Review the sites in the new entry. Imports start disabled. Turn on the
   extension and open or reload <https://example.com/>.
4. Turn the extension off and reload the page to restore its original styling.
   **Remove** deletes the imported copy. Your original folder stays intact.

Save this as `manifest.json`.

```json
{
  "manifest_version": 3,
  "name": "Room to read",
  "version": "1.0",
  "content_scripts": [
    {
      "matches": ["https://example.com/*"],
      "css": ["reader.css"]
    }
  ]
}
```

Save this as `reader.css`.

```css
body {
  background-color: #e6f4ee !important;
  color: #17362e !important;
  line-height: 1.65;
}
h1 { letter-spacing: 0.02em; }
```

The same example works with `"manifest_version": 2`. Heion copies the
manifest and referenced files into the current profile's `extensions.json`.
Changing or deleting the folder later cannot change the approved copy. To
update it, remove the entry and import the new folder. Each profile has its
own list. Private tabs, internal pages and local files are excluded.

## Site access and CSS

A content script must name its CSS files and give explicit `matches`.
Use `exclude_matches` to skip particular pages. CSS runs on the top page
when Heion parses the head. Reload open pages after changing an extension.
Some sites can override or remove styles.

- Use `https`, `http` or `*` for both. The host can be exact or include
  subdomains. For example, `https://*.example.com/books/*` covers the site
  itself and its subdomains under `/books/` on any port.
- Use an exact path or a single trailing `*`. The match includes the query
  and ignores the fragment. Use lowercase ASCII hosts and punycode for
  international names. Explicit ports, `<all_urls>`, wildcard-only hosts and
  wildcard public suffixes such as `*.co.uk` are rejected.
- The match patterns are the requested sites for a CSS-only extension. If
  explicit host permissions are present, they must cover every match. Put
  host permissions in `permissions` for V2 or `host_permissions` for V3.
  Each must end in `/*`.
- Use simple element, class, ID or attribute selectors and basic colours,
  typography, visibility, spacing and size properties. The complete property
  list is in [the CSS validator](../src/extensions/css.rs). Imports, resource
  URLs, CSS escapes, variables, nested rules and functions other than numeric
  RGB and HSL colours are rejected.

## Block requests on a site

Here is a separate Manifest V3 example. When the top page is on
`news.example.com` or a subdomain, this rule blocks HTTPS subrequests to
`ads.example.com` and its subdomains. Replace these example hosts in both
files with the hosts you intend to use.

Save this as `manifest.json`.

```json
{
  "manifest_version": 3,
  "name": "Quiet news",
  "version": "1.0",
  "permissions": ["declarativeNetRequestWithHostAccess"],
  "host_permissions": ["https://*.ads.example.com/*"],
  "declarative_net_request": {
    "rule_resources": [
      { "id": "local", "enabled": true, "path": "rules.json" }
    ]
  }
}
```

Save this as `rules.json`.

```json
[
  {
    "id": 1,
    "action": { "type": "block" },
    "condition": {
      "requestDomains": ["ads.example.com"],
      "initiatorDomains": ["news.example.com"]
    }
  }
]
```

Heion checks the destination against the host permissions on every request.
The rule can use `requestDomains` or a single `urlFilter` of the form
`||ads.example.com^`. The optional `initiatorDomains` restriction uses the
top page's host. Omitting it allows blocking those destinations across
ordinary web pages. This subset excludes main page navigations and requests
to the top page's own URL. It also accepts the `declarativeNetRequest`
permission, with the same explicit host checks. Disabling an extension stops
blocking future requests. Reload to restore resources already blocked.

## Compatibility and limits

Heion accepts enabled static block rules, local CSS and the toolbar
controls described above. JavaScript, service workers, background pages,
scripted popups, browser APIs, extra permissions,
resource-type filters, redirects, header edits and dynamic rules are
unsupported. Heion refuses an unsupported manifest or condition during
import so that it cannot silently widen a rule. Heion does not run an
extension updater or open arbitrary archive links. A CSS entry’s `run_at`
does not change when the browser applies its persistent styles.

Each profile supports 16 imports. Each import allows 32 files,
256 KiB in total, 64 site patterns and 256 rules. Use relative paths with
forward slashes, letters, digits, hyphens, underscores and periods.
Reference each file once. Hidden paths, parent paths, symbolic links and
special files are rejected.

See the [manifest fields](https://developer.chrome.com/docs/extensions/reference/manifest/content-scripts),
[match pattern syntax](https://developer.chrome.com/docs/extensions/develop/concepts/match-patterns)
and [request rule reference](https://developer.chrome.com/docs/extensions/reference/api/declarativeNetRequest)
for the broader formats. The limits listed here apply in Heion.
