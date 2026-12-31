# Extensions in Heion

Heion 0.3.2 supports a subset of Manifest V2 and V3.
You can install extensions from local folders, the Chrome Web Store and
Firefox Add-ons. They start disabled. Only enable extensions you trust.

**Before you enable one**, review its sites and permissions. An extension
can read or change the contents of matching pages, hide information or
block requests. Some can read tab titles and addresses. Extensions stay
off in private Spaces.

To try the effect without installing anything, open `heion://updates` and
select **Hide comments** on the sample article. **Show comments** restores
the original view. The example runs offline and leaves your tabs alone.

## Install from a store

1. In a regular Space, open the puzzle menu beside the address bar.
   Choose [Chrome Web Store](https://chromewebstore.google.com/) or
   [Firefox Add-ons](https://addons.mozilla.org/firefox/extensions/).
2. Open an extension’s listing. Choose **Install in Heion** beside the
   address bar or in the puzzle menu. The store’s own install button
   belongs to its original browser. Heion only offers installation on
   the actual listing, after any redirects or consent screens.
3. Review the requested capabilities and sites in the panel. Enable the
   extension to run its scripts. Reload affected pages after enabling or
   disabling page scripts, styles or blocking rules.
4. To update an extension, remove the local copy, install it again and
   review its permissions. **Remove** also deletes the extension’s saved
   data. The installed entry links to its listing.

**Settings → Websites → Extensions** also has direct **Install** buttons
for third-party examples. Select a name to review its listing first.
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
files in memory. The same checks on manifests, paths, scripts, styles and
rules apply to folders and store downloads. Store metadata never authorises
new sites. A rejected package leaves no partial installation.

## Use the toolbar

Open **Extensions** just after the address bar. You can turn an extension
on or off and pin it independently. Pinning a disabled extension keeps
it off. Choose an extension’s name to see its controls. In a narrow window
the full list stays in the menu. Pins are saved with the profile and
hidden in private Spaces.

Heion reads `action` (V3) or `browser_action` (V2). A title and PNG icon
are optional. For an enabled action with a background script and no popup,
click the pin or choose **Run extension** from its menu to trigger
`onClicked`. For an action with a local `default_popup`, Heion draws
supported elements in its own theme.

- **Interactive popup.** Try [Simple Click Counter (V3)](https://chromewebstore.google.com/detail/obmlbfmagbgddcnmhnegnljdmhfnfgmc)
  or [Click Counter (V2)](https://addons.mozilla.org/firefox/addon/my-click-counter/).
  Enable and pin one, open the pin, press **+**, then reopen the popup. The
  number should persist. Turning it off stops its scripts and keeps its
  saved data. If a script stops with an error, turn it off and on to retry.
- **Static popup.** Headings, text, dividers, expandable sections and HTTPS
  links work without JavaScript. Try **Load unpacked…** with the
  [sample folder](../tests/extensions/reader). Pin **Room to read**, enable
  it, open the pin and expand **About this style**. Follow **Read an example**
  to see the style on example.com.

## JavaScript and background tasks

Each scripted extension has a supervised child process. The popup,
background and individual page documents have separate QuickJS contexts.
Closing the popup discards its document and scripts, so save anything you
need next time.

The [extension host](../src/extensions/runtime/process.rs) waits for the
child to confirm [platform isolation](../src/extensions/runtime/sandbox.rs)
before it sends the package, saved state or page data. This uses Seatbelt
on macOS, seccomp on supported Linux targets and AppContainer on Windows.
If setup fails, Heion stops the host. A failed launch can prevent an
extension from running even when its manifest imports correctly.

On Windows, keep `heion-extension-host.exe` beside `Heion.exe`. If you use
the portable version, extract the whole zip before launching Heion.

| Manifest entry | Supported behaviour |
| --- | --- |
| V2 `background.scripts` or `background.page` | Ordered classic scripts or a local HTML page with packaged scripts. Persistent by default. Set `persistent` to `false` for an event page. |
| V3 `background.service_worker` | A classic script or a module with `"type": "module"`. No `window`, `document` or `localStorage`. |
| V3 `background.scripts` | Firefox-style non-persistent background scripts. Choose one background entry per extension. |
| V2 or V3 `default_popup` | Local HTML with packaged classic or module scripts. Basic selectors, text updates and events work with buttons, text fields, checkboxes, radio buttons, sliders and lists. |
| V2 or V3 `content_scripts` | Packaged JavaScript and CSS on [explicitly matched web pages](#content-scripts). |

Use separate `.js` or `.mjs` files, for example
`<script src="panel.js"></script>`. Modules can import packaged dependencies
using relative paths like `./lib/count.js`. For classic background scripts,
use literal paths in `importScripts("helpers.js")`. Inline scripts, HTML
event handlers and remote script sources are rejected. The popup supports
a small [document API](../heion-extension-host/src/dom.js) and a
[subset of CSS](../heion-extension-host/src/popup_styles.js). Use local
stylesheets, style blocks or inline styles. Heion lays out supported
flex rows, columns and simple grids with Taffy and draws native controls.
Check spacing, colours and wrapping at narrow widths. Unsupported styles
can change the layout. Popups cannot load remote assets, submit forms over
the network or show password and file inputs.

The [API subset](../heion-extension-host/src/api.js) is available under
`chrome` and `browser`.

- **Runtime.** Read the manifest, listen for installation, startup and
  suspension, and exchange messages within the extension. Use
  `runtime.sendMessage` or `runtime.connect` to reach its background and
  `tabs.sendMessage` or `tabs.connect` to reach its own content scripts.
- **Tabs.** Declare `tabs` or `activeTab` in the manifest to enable
  [tab queries and messaging](../heion-extension-host/src/browser.js)
  for popups and background scripts.
  Heion filters `tabs.query`, `tabs.get` and creation, activation, update
  and removal events by access. The `tabs` permission allows reading titles
  and addresses of regular web tabs. For an action that needs only the
  current tab, request `activeTab` instead. Access begins when the user
  invokes the action. See [running scripts on demand](#running-scripts-on-demand)
  for when an action can also read and change the page.
- **Translations.** Set `default_locale` and include
  `_locales/<locale>/messages.json`. Heion reads the packaged default
  catalogue for `i18n.getMessage` and names such as `__MSG_name__`.
- **Toolbar.** Handle action clicks and set the title, badge text and
  badge colour for the extension. Use `action.setIcon` in V3 or
  `browserAction.setIcon` in V2 with a packaged PNG path such as
  `{path: "icons/active.png"}`. Use literal paths so Heion can include the
  images at import. Remote images and `imageData` are unsupported. Toolbar
  changes apply across tabs.
- **Storage.** Declare `"storage"` in `permissions` to use `storage.local`,
  `storage.sync`, `storage.session` and change listeners. Both `local` and
  `sync` save to this profile only. Nothing syncs between devices.
  `session` stays in memory. Popups and background pages also support basic
  `localStorage` methods.
- **Alarms.** Declare `"alarms"` and provide a background entry to schedule
  work. With the popup closed, a non-persistent background can stop after
  30 seconds of inactivity. Ordinary timers disappear when it stops.
  An alarm can wake it while Heion is running and the extension is enabled.

For an offline example, choose **Load unpacked…** and select
[tests/extensions/tally](../tests/extensions/tally). Enable **Pocket tally**
and pin it. **Add one** sends a message from the popup to a V3 module
worker. Watch the badge change, close and reopen the popup, then try
**Reset**. The sample requests storage only.

See the [runtime tests](../src/extensions/runtime/tests.rs) for examples
of popup messages, storage, ports, worker restarts and store packages.

## Content scripts

List packaged files in `content_scripts[].js` and choose
[site patterns](#site-access-and-css) for each entry. Heion creates an
isolated script context for each matching document. Scripts can query a
[limited copy of its elements](../src/extensions/content/capture.js),
use timers and receive change notifications through `MutationObserver`.
Heion applies supported edits, such as changing a text label or hiding
an element, to the corresponding page.

The copy omits form inputs and editable regions. Long labels can be
truncated and large pages can contain elements outside the copy.
Notifications describe a refreshed copy of the page and can group
several changes together. Scripts cannot use the page’s own JavaScript
variables or run code in its main world.

- Omit `world` or use `"ISOLATED"`. Private Spaces, browser pages, local
  files and extension store pages are excluded.
- To include matching frames, set `"all_frames": true` on a JavaScript-only
  entry. Each frame must match. Put top-level CSS in a separate entry.
- Send messages to the top document by default or specify `frameId` for
  another matching frame. The receiving content script must already
  be running. Reload a page after enabling the extension.

### Try Page tools locally

1. From the repository root, serve the [example article](../tests/extensions/article)
   on your own machine. Leave the command running while you try the extension.

   ```sh
   python3 -m http.server 8765 --bind 127.0.0.1 --directory tests/extensions
   ```

2. In **Settings → Websites → Extensions**, choose **Load unpacked…** and
   select [tests/extensions/page-tools](../tests/extensions/page-tools).
   Check the site access and `activeTab` permission, then enable and pin
   **Page tools**.
3. Open <http://127.0.0.1:8765/article/> in a regular tab. Click the pin,
   choose **Hide comments** and check the article remains visible. Reopen
   the popup and choose **Show comments** to restore the question.
4. Open the same address in a second tab. Each document has its own state.
   Reload to restore the comments. Stop the local server with Ctrl+C.

The popup uses `tabs.query` to find the active tab and `tabs.sendMessage`
to reach [comments.js](../tests/extensions/page-tools/comments.js). The
script changes only the display of `#comments`. Its match pattern covers
`http://127.0.0.1/article/*` on any port. A different host, including
`localhost`, falls outside that pattern.

## Running scripts on demand

An extension can ask to read and change the current page when you open
its toolbar action. This requires `activeTab` and works on the top frame
of a regular web tab. The script runs in isolation against the same
[limited document copy](#content-scripts) as a content script. Private
Spaces, internal URLs, local files and extension store pages stay excluded.
Navigating away ends the grant.

| Manifest | Permissions | Supported call |
| --- | --- | --- |
| V3 | `activeTab` and `scripting` | `browser.scripting.executeScript({target: {tabId}, func})` with a self-contained function, or `files: ["adjust.js"]` in place of `func` for a packaged script. |
| V2 | `activeTab` | `browser.tabs.executeScript(tabId, {file: "adjust.js"})` with a packaged script. |

For a local example, keep the [article server](#try-page-tools-locally)
running and use **Load unpacked…** to select
[Reading mode](../tests/extensions/reading-mode). Enable it and open its
popup over the article. **Change text size** sets the body text to 22 px.
**Use 18 px text** restores the original article size.

The [popup](../tests/extensions/reading-mode/popup.js) queries the active
tab and runs the function only when you press the button. The V3 promise
returns an array with the top frame’s `frameId` of `0` and the function’s
`result`. The button offers the next size based on that result.
The extension declares no site matches or automatic content scripts.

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

A `content_scripts` entry needs explicit `matches` and at least one file
in `js` or `css`. Use `exclude_matches` to skip particular pages. CSS runs
on the top page when Heion parses the head. Some sites can override or
remove styles.

- Use `https`, `http` or `*` for both. The host can be exact or include
  subdomains. For example, `https://*.example.com/books/*` covers the site
  itself and its subdomains under `/books/` on any port.
- Use an exact path or a single trailing `*`. The match includes the query
  and ignores the fragment. Use lowercase ASCII hosts and punycode for
  international names. Explicit ports, `<all_urls>`, wildcard-only hosts and
  wildcard public suffixes such as `*.co.uk` are rejected.
- If the manifest includes explicit host permissions, they must cover
  every match. Put host permissions in `permissions` for V2 or
  `host_permissions` for V3. Each must end in `/*`.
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

Heion rejects unsupported permissions, invalid site patterns and
unsupported request conditions at import. Scripts cannot run in the page’s
main world, access cookies, message other extensions or fetch network
resources. An extension can import successfully and still fail when it
calls a missing API. Heion does not open arbitrary archive links or
update extensions automatically.

Request blocking excludes resource-type filters, redirects, header edits
and dynamic rules. A CSS entry’s `run_at` does not change when Heion applies
its persistent styles.

Each profile supports 16 imports. Each import allows 32 files,
256 KiB in total, 64 site patterns and 256 rules. Use relative paths with
forward slashes, letters, digits, hyphens, underscores and periods.
Scripts can share dependencies. Reference other files once each.
Hidden paths, parent paths, symbolic links and special files are rejected.

An extension can run in up to 16 page contexts at once. Matching frames
and separate early and late scripts count towards that limit. If a script
doesn’t start, close some matching tabs and reload the page.

Scripted HTML pages allow 32 KiB, 512 elements and 32 levels of nesting.
Interactive popups show up to 96 items. Each JavaScript context has a
16 MiB memory limit and a 100 ms execution budget per event. Extension
state, including storage and up to 32 alarms, must fit in 256 KiB.

See the [manifest fields](https://developer.chrome.com/docs/extensions/reference/manifest/content-scripts),
[match pattern syntax](https://developer.chrome.com/docs/extensions/develop/concepts/match-patterns)
and [request rule reference](https://developer.chrome.com/docs/extensions/reference/api/declarativeNetRequest)
for the broader formats. The limits listed here apply in Heion.
