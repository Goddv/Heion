# Settings in Heion 0.3

Open Settings with **⌘,** on Mac or **Ctrl+,** on Linux and Windows.
You can also enter `heion://settings` in the address bar. In a narrow or
short window, use the category menu above the controls.

## Find a setting

Press **⌘F** or **Ctrl+F** in Settings. Try `idle tabs`, `download folder`
or `camera`. Use ↑ and ↓ to select a result, then press Enter to go to
the control. **Back to results** returns to your search. On long pages,
select a group near the top. When space is tight, the groups move into
**In this section**. Search uses control names and related words in your
interface language. To find a login or site, use the list in its section.

| Category in 0.3 | What you can do |
| --- | --- |
| **Profiles** | Switch profiles, import or export bookmarks, restore defaults or erase a profile’s data. |
| **General** | Set the search engine, interface language, trackpad gestures and download folder. On supported Macs, control article summaries in Quiet Mode. |
| **Home & New Tab** | Pick a homepage, show dashboard widgets, change the backdrop or pause wallpapers. |
| **Appearance** | Choose a theme, window base, Space colour and, where supported, a window material. Adjust the accent, motion and page frame. |
| **Tabs & Sidebar** | Arrange toolbar controls and sidebar sections, change tab previews and set when idle tabs go to sleep. |
| **Privacy & Data** | Review sites with stored data, remove cookies and web storage, or clear this profile’s history. |
| **Passwords** | Find, add, remove, import or export saved logins. |
| **Websites** | Manage ad blocking, site permissions, extensions, link handlers, compatibility and developer tools. |
| **About & Updates** | Check Heion and Servo versions, graphics information, update status and release notes. |

## Moving from 0.2

**Privacy & Passwords** has split into three categories. To make a site ask
for camera or microphone access again, open **Websites**, choose **Ask each
time** and reload the site. Manage saved logins in **Passwords**. An exported
password file contains readable passwords. Keep it private and delete it
after use.

**Privacy & Data** has separate controls for visits and website storage.
**Clear History** asks for confirmation and also resets site zoom levels.
Cookies and saved logins stay. To sign out of a single site, look under
**Sites with stored data**.
Removing its cookies and web storage can also remove preferences. Clearing
browsing data leaves IndexedDB databases and cached files in place.

**Sidebar & Window** is now **Tabs & Sidebar**. With the sidebar docked,
choose **Appearance → Page frame → Edge to edge** to put the page flush
against the window. Choose **Card** to bring back the gap and rounded
corners. To make controls follow the Space you’re using, choose
**Appearance → Accent colour → Use the active Space’s accent colour**.

## Resize and manage tabs with the keyboard

Press **Tab** until a short handle appears on the sidebar edge. Press
**←** or **→** to resize it. In Split View, use **↑** and **↓** when
the pages are stacked. Inside New Tab layout editing, focus the move or resize
handle and use the arrow keys to change the widget one grid step at a time.

Automatic sleep starts at **Never**. To change it, open
`heion://settings/tabs/sleep`. This timer applies to all Spaces.
In **Tab Management**, select **Awake** and search or choose a Space to
narrow the list. **Sleep Background Tabs** shows how many matching tabs
it can put to sleep. Active and split pages, pins, loading pages and playing
media stay awake. **Clear Filters** restores the list when nothing matches.
Save any work first. Sleeping pages reload when you select them and can
lose text you typed. The memory reading covers Heion as a whole.

## Match New Tab to the window

In **Appearance → Base**, choose **Basic** for a plain window or **Neutral**
for a hint of your accent colour. Both keep the accent on controls. Older
profiles using **Crisp** now use **Neutral**.

On supported systems, **Window material** sits below those choices. Pick
**Frosted** or **Liquid Glass** on a Mac with Liquid Glass, **Solid** or
**Glass** on earlier Macs, or **Mica** or **Acrylic** on Windows 11
22H2 or later when Windows accepts a backdrop. Linux and systems without
a native backdrop show only the base choices. Settings search follows
the same rule.

In **Home & New Tab**, choose the Heion page, then **Backdrop → Static →
Match window**. New tabs follow your base and material. Select **Appearance**
under the tile to change either one. To go back, select the current
backdrop beside **New Tab**. With Reduce Transparency on Mac or
without a system backdrop, new tabs use an opaque base.

## Choose a scene or picture

In **Home & New Tab → Backdrop**, select a scene to use it in new tabs.
Fjord uses your accent for the aurora and its reflection. In light mode,
Horizon shows sunrise over Earth’s clouds and oceans. Wave links the moving
points with fine strands. Your accent colours the aurora and wave.
Aurora, Tidelight and Afterglow offer softer gradients with drifting
curtains, reflected light and layered hills. On software renderers,
Fjord, Horizon and Wave use still pictures to save power.

If a saved photo is unavailable, New Tab and the backdrop picker show
**Grid**. The saved choice returns when Heion can load the picture again.

On Mac, choose an Apple aerial already on disk or download an individual
movie. Aerials keep their original colours. Turn off **Animate wallpapers**
to hold the scene still. The desktop’s reduced motion setting also pauses
animation. Your preferred animation speed stays saved.

## Calls, ads and extensions

In **Websites**, choose **Ask each time** to revoke a permanent grant.
While a site is using a device, select the camera or microphone beside
the shield in the address bar. When both are active, their icons share
one button in the current Space’s colour, even with a fixed window accent.
Choose **Stop sharing** for the relevant tab, or use its device indicator
in the tab list. Private Spaces never save grants.

The **shield** beside the connection icon opens **Ads & trackers**. A
check mark means blocking is on. On a website, select the shield to see
how many requests Heion blocked for that host this session. To make an
exception, turn off **Block on this site** and select **Reload**. The
connection icon still opens certificate details and site permissions.
With the address bar visible, press **F6** to focus the connection icon,
then **Tab** to reach the shield. Press **Enter** to open it and **Esc**
to close it.

On a built-in page such as Updates, the shield takes you straight to the
global setting. Private Spaces follow that setting, ignore site exceptions
and keep no counts.

### Manage extensions

In the development build, open **Settings → Websites → Extensions**.
Select an example’s name to review its store listing or **Install** to add
it directly. To [browse either store](EXTENSIONS.md#install-from-a-store),
open the puzzle menu after the address bar, choose a store and open a
listing. Choose **Install in Heion** next to the address bar or in the menu.
**Load unpacked…** imports a local folder.

Extensions start disabled. Check the sites and capabilities listed before
enabling one. A background script can run while its popup is closed.
Reload affected pages after changing styles or blocking rules. These work
independently of **Ads & trackers** and skip private Spaces.

Try **Simple Click Counter** from the Chrome Web Store or **Click Counter**
from Firefox Add-ons. After enabling it, open it in **Extensions** and
select **+**. Close and reopen the popup to see the saved count. Use
**Pin to toolbar** for quicker access. Pinning a disabled extension keeps
it off. An extension with a toolbar action but no popup may offer
**Run extension** instead.

To stop an extension, turn it off. Its saved data stays in this profile
on this device. **Remove** also deletes that data. Private Spaces hide
the list and pins.

## Keep profiles and Spaces separate

Each profile has its own Spaces, logins, website data and settings. Opening
another profile restarts Heion. To bring in bookmarks from another browser,
select the destination Space first, then choose **Profiles → Bookmarks**.

Under **Profiles → Reset Heion**, **Restore Default Settings** keeps your
tabs, history, logins and site data. **Erase Everything** permanently removes
the current profile’s data, including saved passwords. Other profiles stay.

## Go straight to a task

Enter these addresses in the address bar. Opening a setting leaves its value
unchanged.

| To do this | Open |
| --- | --- |
| Choose where files are saved | `heion://settings/downloads` |
| Find a downloaded file | `heion://downloads` |
| Review your options for clearing history | `heion://settings/history` |
| Look up a page you visited | `heion://history` |
| Change the window base and material | `heion://settings/base` |
| Change the backdrop | `heion://settings/backdrop` |
| Adjust when tabs sleep | `heion://settings/tabs/sleep` |
| Review permission decisions | `heion://settings/permissions` |
| Manage extensions | `heion://settings/extensions` |
| Check update status | `heion://settings/updates` |
| Read the bundled changelog | `heion://updates` |

In the development build, try the sample counter or seek in a video on
the Updates page. Both previews work offline and leave your extensions and
tabs alone. **Extensions** opens the corresponding settings. Update options
depend on [how you installed Heion](UPDATES.md).
