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
| **Appearance** | Choose a theme, accent and Space colour. Adjust motion and the page frame. |
| **Tabs & Sidebar** | Arrange toolbar controls and sidebar sections, change tab previews and set when idle tabs go to sleep. |
| **Privacy & Data** | Review sites with stored data, remove cookies and web storage, or clear this profile’s history. |
| **Passwords** | Find, add, remove, import or export saved logins. |
| **Websites** | Review site permissions and links opened by sites. Manage compatibility and developer tools. |
| **About & Updates** | Check Heion and Servo versions, graphics information, update status and release notes. |

## Moving from 0.2

**Privacy & Passwords** has split into three categories. To make a site ask
for camera or microphone access again, open **Websites**, forget its saved
answer and reload the site. Manage saved logins in **Passwords**. An exported
password file contains readable passwords. Keep it private and delete it
after use.

**Privacy & Data** has separate controls for visits and website storage.
**Clear History** asks you to confirm the profile. Cookies and saved logins
stay. To sign out of a single site, look under **Sites with stored data**.
Removing its cookies and web storage can also remove preferences. Clearing
browsing data leaves IndexedDB databases and cached files in place.

**Sidebar & Window** is now **Tabs & Sidebar**. With the sidebar docked,
choose **Appearance → Page frame → Edge to edge** to put the page flush
against the window. Choose **Card** to bring back the gap and rounded
corners. To make controls follow the Space you’re using, choose
**Appearance → Accent colour → Use the active Space’s accent colour**.

In **Home & New Tab**, choose the Heion page to use a built-in backdrop.
Fjord uses your accent for the aurora and its reflection. In light mode,
Horizon shows sunrise over a bank of clouds and Wave links the moving
points with fine strands. Your accent colours the aurora and wave.
Aurora, Tidelight and Afterglow offer softer gradients with drifting
curtains, reflected light and layered hills.

On Mac, choose an Apple aerial already on disk or download an individual
movie. Aerials keep their original colours. Turn off **Animate wallpapers**
to hold the scene still.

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
| Change the backdrop | `heion://settings/backdrop` |
| Adjust when tabs sleep | `heion://settings/tabs/sleep` |
| Review permission decisions | `heion://settings/permissions` |
| Check update status | `heion://settings/updates` |
| Read the bundled changelog | `heion://updates` |

On the Updates page, select the Fjord picture to preview day or night. Your
theme stays the same. **Backdrop** and **Appearance** open the relevant
settings. Update options depend on [how you installed Heion](UPDATES.md).
