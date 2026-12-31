# What's new in Heion

## Unreleased

## 0.3.2 — 31 December 2026

### Extensions

- Open Extensions next to the address bar to turn extensions on or off
  and pin favourites. Compatible extensions can change pages on the sites
  listed in their permissions, run in the background and show interactive
  popups.
- Check which tabs an extension can read. Some can see the titles and
  addresses of regular web tabs. Others get the current page’s title and
  address when you open the extension. Some can change the current page
  when you click their button. Extensions stay off in private Spaces.
- Browse the Chrome Web Store or Firefox Add-ons from the Extensions menu.
  Open a listing and choose Install in Heion. Review permissions before
  enabling an extension.
- Try a counter from either store in Settings → Websites → Extensions.
  Press the plus button and reopen the popup to see your count. Extension data stays
  on this device. Removing an extension deletes its saved data.
- In Updates, hide the comments on a sample article or try seeking in a
  video. Both previews work offline without installing anything.

### Calls and streaming

- Streams can start sooner, wait for missing video and resume when it
  arrives. Drag the timeline back and forth or keep watching when a site
  adds more video at the end.
- Closing a video while it loads or seeks is more reliable. Heion frees
  the buffered video when you leave the page.
- Voice and video calls now use ropus for Opus audio.

## 0.3.1 — 31 December 2026

### Appearance and keyboard controls

- In Updates, try the new keyboard controls, put a sample tab to sleep,
  answer a camera or microphone request and test ad blocking. All four
  previews work offline. Find earlier versions in Release History.
- Press Tab to find the sidebar handle, then use the left and right arrow
  keys to resize it. Try it in the Updates preview.
- Keyboard focus is easier to see. Selected buttons and tools keep their
  labels legible against your accent colour.
- Windows are calmer in light and dark, with less of your Space colour.
  Text in New Tab stands out on photos.
- On Windows, the address bar, the tools below your tabs, menus and
  dialogs match the calmer window. They take on less of your wallpaper’s
  colour, and small text in them is easier to read.
- On Linux, and with the Frosted material on any system, text in dialogs,
  menus and tab previews is easy to read over bright and dark pages.
- Use the arrow keys to adjust Split View, move and resize New Tab widgets
  and position a cropped photo.
- The active tab marker moves smoothly when you change direction.
  Reduce Motion keeps it still.

### Tabs and memory

- Heion releases memory sooner when a page is discarded and does less
  work when you switch tabs. On standard-density displays,
  tab previews use less memory.
- Sleeping background tabs leaves pinned tabs, loading pages and playing
  media alone. Save edits before putting a tab to sleep.
- Tabs that show the same large picture can use less memory. Open
  Tab Management to see which tabs are awake and how many can sleep.
  Try sleeping a sample tab in Updates.
- Opening an embedded 3D preview no longer freezes graphics on the
  rest of the page.

### Camera, microphone and calls

- When a site asks to use your camera or microphone, you can block it,
  allow it once or always allow it. The camera and microphone share one
  button in your Space colour. Select it to see who is using them and
  stop sharing. Try the sample prompt in Updates.
- The camera preview starts more reliably with the microphone on.
  The sharing button stays visible while the page finishes loading.
  The other person’s video can start even if the page adds the player late.
- Video calls can use a site’s relay server. Echo cancellation helps keep
  the other person’s voice out of your microphone. Compatibility with
  calling services and hardware is still being tested.
- Stopping the microphone clears the site's level meter and lets other
  sounds on the page keep playing. Calls now work when a site requests
  44.1 kHz microphone input.

### Site permissions and protection

- Choose which sites can send notifications or see your location.
  Select the lock in the address bar or open Websites in Settings to
  block access, ask each time or allow it.
- Heion blocks many ads and trackers. Select the shield beside the
  connection icon to see the count. Heion checks the site inside a frame
  when the page supplies that information. If a site breaks, turn blocking off
  for that site and reload. To reach the shield from a web page, press
  F6, then Tab. Try the Protection demo in Updates.
- In Settings → Websites, try an unpacked extension that changes a
  site’s style or blocks selected requests. Only a limited set of
  Manifest V2 and V3 features is supported.

### Web pages

- Photo walls and card lists built with the new CSS Grid Lanes layout fit
  together without gaps.
- Heion quits even while a page is waiting for an answer to its message.

### Linux

- The AppImage fixes a problem where calls connected but
  nobody could hear or see the other person.
- You can save files on a new account that has no Downloads folder yet.
  Heion creates the folder.
- Heion handles malformed desktop messages that could interrupt
  desktop services or consume excessive memory.

## 0.3.0 — 29 December 2026

- Welcome to Heion 0.3, codenamed Fjord. Switch projects from the Space
  name in the sidebar. Use the address bar to search the web, find a tab
  or run an action. The New Tab button stays in reach while you scroll.
- In Appearance, choose Basic for a plain window or Neutral for a hint of
  your accent colour. Select Match window in the New Tab backdrop picker
  to use the same style and glass there. Crisp now opens as Neutral.
- Settings only shows glass options your window can use. If your graphics
  driver needs a still picture, Heion stops redrawing the scene once it
  settles.
- If a photo is missing, Settings now shows the same Grid as New Tab.
  Your photo returns as soon as it loads.
- The 0.3.0 previews showed Horizon by day and night, compared Basic and
  Neutral, and let you adjust the volume of two silent sample tabs.
- Look for sunlight on the ocean in Horizon and fine threads of light
  in Wave. In light mode, your Space colour stands out against a softer
  sky. Aurora, Tidelight and Afterglow have new layers of light and motion.
- Use the arrow keys to switch sections in Settings. The highlight and
  its outline travel together. Turn on Reduce Motion for instant changes.
- Search Settings for what you want to do. In Home & New Tab, choose
  what opens in a new tab and set your homepage address together.
  Look under Tabs & Sidebar for layout and tab sleep.
- Scrollbars now sit beside the cards on Updates, Settings, History,
  Downloads and Tab Management.
- Passwords and Websites each have a place in Settings. Use Websites
  to review permissions. In Privacy & Data, Heion asks before clearing
  your history and explains that this also resets site zoom.
- Preview your choices during setup. Your Space colour lights the aurora
  over the fjord and its reflection in the water.
- On Mac, use an aerial wallpaper already on your computer or download
  one from New Tab. The video keeps its original colours. Turn off
  Animate wallpapers to keep the picture still.
- Find a playing tab, filter History by site or search Downloads for a
  file. Close Duplicates keeps the first visible copy in each Space.
- Click a playing tab’s speaker to change the volume, then click again
  to mute. Heion remembers the level for each tab. Silent videos no
  longer show a speaker.
- When a website loads a script in stages, Heion waits for the script to
  finish before reporting any error.
- Numbered lists on websites count correctly. Video players can show
  the length of a file sooner. If a site saves a group of files and
  one download fails, Heion keeps the previous set.
- On Linux, Debian, RPM and Arch packages include the dependencies
  needed to open Heion on a minimal X11 desktop.
- Starting with this version, Restart to Update reopens Heion after a
  Debian or RPM package update. If an older version closes while updating
  to 0.3, open Heion again from your applications menu.

## 0.2.9.3 — 28 December 2026

- If a site cancels a save, Heion keeps the last complete version. Sites
  can also retry if Heion quits while setting up storage.
- This fix cannot recover records already lost. If you switch back to an
  older version, some newly saved records may appear without their IDs.
- After a restart, sites can find and delete saved databases even if a
  write was interrupted. When you move or copy a profile, sites use the
  data in that folder.
- Skipping back now waits for the scene to load. Videos hold their last
  frame at the end. We fixed a crash when closing a video during playback.
- YouTube’s menu shows Home, Shorts and your other links again. Missing
  button icons are back, and logos across the web keep their proportions.
- Menus and banners animate smoothly. Gradient text is readable again,
  and pictures blended with a background show the right colours.
- Press ⇧⌘A on Mac or Ctrl+Shift+A on Windows and Linux to find open tabs
  by title, address or Space. Close Duplicate Tabs keeps distinct addresses.
- Click a tab’s speaker to mute it without pausing playback. Each playing
  tab stays awake, even when you pause or close another.
- History scrolls faster and shows dates for older visits. Downloads show
  progress even when the file size is unknown.
- It’s easier to see which control has keyboard focus in Downloads, Tabs,
  Settings and Updates.
- Updates follows your light or dark theme. The Privacy & Passwords button
  keeps its rounded corners when you move the pointer over it.
- This version included offline previews of a failed save and YouTube
  controls. Privacy settings explain what Clear Data removes.
- Heion’s Dock icon stays the same size in light and dark mode on macOS.

## 0.2.9.2 — 28 December 2026

- Sites that stream their video now play on Windows, in HD too, and AV1
  videos show their picture. YouTube plays as well, but it often stops
  loading after about a minute, and jumping further ahead then fails.
- On Windows and Linux, double-click the top of the window to maximise it, or
  right-click there for the window menu.
- On Windows and Linux the minimise, maximise and close buttons no longer
  cover websites. They have a slim row of their own at the top of the window,
  and every page starts below it.
- Buttons, fields, cards and menus now have the corners of the system you are
  on: crisp on Windows 11, softer on Linux, and round on the Mac.
- The address bar finishes addresses for you. Type the start of a site you
  have visited and press Return to open it. Results show each site's icon and
  name, and Command-Return opens one in a new tab.
- You can stop a page that is loading: the reload button turns into a stop
  button, and Escape or Command-period works too.
- Links you Command-click, middle-click or open from the right-click menu now
  load in the background. Hold Shift as well to go straight to them. On
  Windows and Linux, use Control.
- Clicking a link no longer opens a new tab by mistake after you switch to
  another app and back, or after you use the address bar's shortcut.
- Heion remembers how far you zoomed in on each site.
- The back and forward buttons on your mouse work, and a middle click on a tab
  closes it. On the Mac, Shift-Command and the bracket keys switch tabs.
- Private Spaces are more private: their downloads are listed separately and
  forgotten when you close the last one, the address bar there suggests
  nothing from your history, and tabs cannot be moved in or out.
- In dark mode, sites that were only made for light mode are readable again.
  Some showed pale text on white. Pages with no background of their own are
  now white, as in other browsers, and pages with a dark mode stay dark.
- Some pages that had finished loading kept showing the loading sign. They no
  longer do.
- If the file with your open tabs is ever damaged, Heion keeps a copy of it
  instead of writing over it.
- Both pages in Split View stay loaded, and a fullscreen video no longer
  shares the screen with the page beside it.
- You can choose a folder for each download by turning off Save files
  without asking where in Settings.
- Downloads and History are easier to read in a narrow window and work better
  with VoiceOver and the keyboard.
- Deleting a profile named Photos no longer deletes the other profiles'
  pictures.
- On Windows, uninstalling Heion removes only its own files from its folder,
  and the one-step installer also works when started from PowerShell 7.
- Heion runs on the newest Servo engine, which draws some SVG pictures more
  exactly and shows real small capitals.
- Jumping ahead in a streamed video now works on more sites. Before, the video
  could stay where it was, or the page could freeze.
- Streamed videos no longer fail to start now and then, which mostly hit the
  first one after opening Heion.
- On the Mac and Linux, streamed videos and music can now use Opus sound, as
  they already could on Windows.
- Streamed audio that plays to its end now always counts as finished.
- Heion now speaks Brazilian Portuguese, thanks to jlucfarias.
- On Linux, a faulty message from another program can no longer stop Heion's
  notifications, file dialogs and light and dark switching until you restart
  it.
- On the Mac, the part that installs small updates is better protected
  against damaged files.
- Some icons that showed up as a tiny dot in the corner of their space are now
  drawn at their full size.

## 0.2.9.1 — 23 December 2026

- On Windows the window follows the mouse again when you drag it. On slower
  computers it could start late or not move at all, and after a quick click
  near the top it could stop moving until Heion was restarted.
- Heion runs on the newest Servo engine, which shows some forms, buttons and
  tables more as their authors meant them.

## 0.2.9 — 22 December 2026

- The new tab page is new. It opens on Horizon, a planet's edge under a
  moving aurora, with a large clock, a greeting and your cards along the
  curve. Move the pointer and the sky moves with it; click it for a ripple.
- There is a second moving backdrop, Wave, a rolling sheet of light. All the
  backdrops you had are still there.
- If you never changed your new tab page, it switches to the new look. If you
  arranged your own cards or chose another backdrop, those stay. The plain
  Grid backdrop becomes Horizon once; you can pick Grid again.
- Setting up Heion for the first time is a new experience too. You choose
  your new tab backdrop and see it come up behind the page straight away,
  and you choose your search engine. Each step is short, with very little
  to read.
- The base colour in Settings, under Appearance, is now one of three: Basic is
  plain light or dark, Neutral takes some of your accent colour, and Crisp
  does too with more contrast. This replaces the accent strength slider. If
  you had picked another base colour, Heion moves you to Neutral, and if your
  slider was all the way down, to Basic.
- Your search engine now shows its own icon: in the address bar, on the new
  tab page, in Settings and while you set Heion up. In the address bar it
  tells you when what you type will be searched for. Addresses show a globe.
- Light mode is clearer and more colourful. Every backdrop is easy to see in
  it and takes on your accent colour, and Aurora, Tidelight and Afterglow
  have daytime versions of their own. Cards stand out from the page in
  Settings and elsewhere, and coloured buttons, links, icons and the
  see-through sidebar are easier to read, even over a dark desktop.
- Backdrops are sorted into animated, static and your own. You can keep
  several pictures, and rename, adjust, replace or delete each one.
- Edges light up in your colour as the pointer comes near them, all through
  Heion: on cards, fields, buttons, menus and the sidebar.
- Cards and fields on the new tab page match the backdrop: frosted on
  Frosted, clear Liquid Glass on the others.
- The background of GitHub's home page no longer flashes black and white
  when you move the pointer over it. Other drawings that change as you use
  a page stay steady too, and more of them show their right colours.
- Built on the newest Servo engine.

## 0.2.8.2 — 21 December 2026

- GitHub's home page shows up again instead of staying blank, and other
  sites that start, pause or finish animations from their scripts now
  work.
- Videos that a page jumps to a point in before playing now play instead
  of freezing, among them the product video on GitHub's home page.
- The sidebar stays frosted while you type in the address bar, instead of
  turning see-through.
- Built on the newest Servo engine.

## 0.2.8.1 — 21 December 2026

- A mouse wheel now scrolls smoothly: each click glides the page instead of
  jumping, and quick clicks run together into one motion. Turn it off in
  Settings › Appearance › Motion › Smooth scrolling. Trackpads are
  unchanged.
- Many sites look the way they should. Icons drawn with CSS masks, on
  Wikipedia, MDN and elsewhere, are no longer solid squares. Shapes cut
  with polygons are clipped, so hidden text on eBay and other sites stays
  hidden. Text that sites limit to a few lines stops with an ellipsis.
  GitLab's side panel no longer covers the page, and its titles no longer
  run under their badges.
- Notion, Instagram and other apps that wait on newer web features get
  further: Web Locks and service worker readiness now work, and pages that
  pause while loading their scripts no longer report a false error.
- Secure sites that end a page by closing the connection now load.
- Pages build and restyle faster, often by a tenth to a fifth, on macOS
  and Linux. On Linux and Windows, frosted glass under menus and cards is
  now drawn by the graphics card, so opening one no longer makes the window
  stutter.
- Built on the newest Servo engine.

## 0.2.8 — 20 December 2026

- When Heion is in the background, a site's notification now shows up in
  your system's notifications too: Notification Centre on macOS, the
  desktop's notifications on Linux, and a notification on Windows. Click
  it to go straight to the tab that sent it.
- Clicking a notification inside the Heion window also takes you to its
  tab.
- A site's picture shows in its notification.
- One tab's notifications no longer replace another tab's.
- Built on the newest Servo engine: drop-down menus centre their text
  properly, and WebGL handles some image formats correctly.

## 0.2.7 — 18 December 2026

- Heion offers to save your password when you sign in on a site, and to
  update it when you change it. If the site turns the password down, there
  is no offer.
- Click into a sign-in field and your saved logins for that site drop down
  below it. Pick one to fill the form. This works in sign-in boxes that a
  page shows from another site, too.
- If a password can't be saved to the keychain, a notice tells you why.
- Sites such as webmail can offer to open links like mailto:. Heion asks
  first, and Settings › Privacy lists every site you allowed or blocked
  under "Links opened by sites".
- Links meant for another app, such as mailto: and tel:, now ask
  whether to open that app instead of showing "Can't reach this site".
- Sites now know how much of the screen is free: they leave room for the
  Windows taskbar and the Linux panels, as they already did for the Mac's
  menu bar and Dock.
- The sidebar's widget shelf, with its clock and media player, is gone.
- Every download now includes the licences of everything Heion ships.
- Built on the newest Servo engine: picture frames further down a page load
  as you scroll near them, web fonts load more reliably, and much more.
- On macOS, the updater has a security fix.
- On Linux, the Flatpak uses the GNOME 51 runtime.
- On Windows, the installer works on more systems, and if it fails it says
  why.

## 0.2.6.6 — 14 December 2026

- Sites that draw their own mouse pointer now show it, with smooth edges.
- On Linux, the AppImage now runs on Ubuntu 22.04 and newer.
- Pages with many pictures load faster: images further down wait until
  you scroll near them.
- If you use the Flatpak from GitHub, Heion starts with fresh settings after
  this update, because its Linux name changed.
- On Linux, Heion's listing reads the same in the Snap Store as in your
  software centre.
- Private Spaces: press ⇧⌘N for a Space that forgets everything when you
  close it: no history, no cookies, no saved tabs.
- Split View: put two pages side by side with ⌘\. Drag the divider to
  resize them, or stack one above the other.
- Tab previews: rest the pointer on a tab to see a picture of it.
- Share: send a page to Mail, Messages, AirDrop, Notes and more from
  File › Share… or a tab's menu.
- Quiet Mode: press ⇧⌘R or the book in the address bar to read just the
  article, without ads or clutter. On a Mac with Apple Intelligence, a
  short summary sits at the top.
- Sites that turn Heion away: open the site card from the lock in the
  address bar and tell the site Heion is Firefox, Chrome or Safari. Report a
  broken site from the same card.
- Updates in Settings: see your version, check for updates and choose how
  often Heion updates itself.
- A fresher look: menus, cards and notifications are frosted glass, sleeping
  tabs show a moon, and the sidebar's shortcuts sit on their own bar.
- The zoom level in the address bar opens into buttons without hiding the
  address.
- Developers can inspect pages with Firefox's tools, from Settings › Privacy
  & Passwords.
- On Windows, the window uses Mica and Acrylic, and pages no longer start
  below the window buttons.
- Built on the newest Servo engine, with its latest fixes.
