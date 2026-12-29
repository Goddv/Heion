# Heion Fjord

An experimental interface based on heion-v0.2.9.3. Keep the release and its update channels separate. The original experiment was developed in the shared heion/next-ui worktree and has since been integrated into main.

## Design brief

Keep Heion recognisable with its two light bars, vertical tabs, independent spaces and a broad view of the web. Bring the cyan and iris of the icon into the window. Give the active page a distinct silhouette, let inactive rows recede, and make the controls feel like one instrument. Reserve the strongest image and the most motion for New Tab. A site should always have the user's attention when it is open.

## Sequence

1. Draw two directions at the same size. Compare a quiet, luminous sidebar beside a landscape with a compact, higher contrast treatment. Include light and dark, a long tab title, audio, a command search and a narrow window. Use fictional history in samples.
2. Build an interactive prototype. Test how quickly the current tab can be found, whether the page edge stays quiet and how clearly the address and workspace read. Check the motion with and without animation. Record a choice before editing the native app.
3. Coordinate the sidebar, address bar, tabs, tools, page frame and command bar with the New Tab image and clock. Keep existing controls, privacy cues, themes, layouts, keyboard shortcuts, translation, wallpaper and widget options.
4. Implement in native Rust and egui. Animate changes in selection, command focus and pointer feedback with a common clock, limited to the controls that changed. Keep hit regions still and use the user's reduced motion setting. Make the experiment runnable with its own profile.
5. Check native builds in both appearances, at narrow widths, with and without motion, on real pages and internal views. Revisit results side by side with the mockups. Capture the actual result and package it for testing. Keep the interactive studies available for review.

## Choice after prototyping

[The first Stitch study](https://stitch.withgoogle.com/projects/6966715759239884205) leaves generous room around the tabs. Its clock lands on the high contrast skyline. Move that group into the open sky, roughly a third of the way down. The light study needs deep blue text and a bright search surface. Use the paired glacial scenes in this directory's [interactive study](index.html). Both images were created for Heion and are bundled locally.

The expanded sidebar wins for daily work. A narrow rail fits windows under pressure but hides the meaning of repeated icons. Keep it as a choice. Use a single selected row with a short luminous edge, unboxed background tabs, a small dimensional space marker, soft corners and a grounded tool shelf. Keep the system window buttons and site identity untouched.

In the study, use the bottom-right buttons for light and compact modes. Click a tab, search with Command-K or Control-K, then press Enter or Escape. Those interactions change a fictional tab list over a fixed landscape so that the chrome can be compared on the same background. The browser keeps real web search, page navigation and its own shortcuts.

## Preview name

Fjord is the name of the experiment and the new landscape. Afterglow was the working title. The earlier wallpaper of that name remains available and keeps its saved identity.

## Whole-window pass

1. Test a second arrangement on a real task. Move navigation out of the expanded sidebar into a horizontal toolbar. Leave room for window controls at both ends, with the site identity in the middle. Put the tab overview, tab search, Split View and favourite control within reach. Keep the narrow and overlay layouts usable.
2. Give the sidebar one job, switching context. Put a direct Space picker above favourites and pinned sites, then open tabs. Anchor New Tab above the profile and library shelf. Retain drag targets, keyboard access, private indicators and folder editing.
3. Rework built-in pages as a family. Use quick filters to narrow history, files and open tabs. Give Settings navigation, search and controls the same visual hierarchy. Make active, pressed, focused and disabled states distinct throughout. Use system curves and theme motion.
4. Compare the [window prototype](window.html), [tab overview](tabs.html), [library](library.html) and [Settings](settings.html) in both appearances. Check the real app's transitions, content geometry and keyboard paths at small and wide sizes. Capture the native UI on a working page and when switching tasks.

## Platform checks

- On macOS, keep the traffic lights clear, including the wider screen sharing indicator. Let site navigation travel with the page and keep tab selection visible in the sidebar. See Apple's [toolbars](https://developer.apple.com/design/human-interface-guidelines/toolbars) and [sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars).
- On Windows, leave the caption buttons and drag space usable, even when the sidebar is hidden. Use Segoe UI Variable when installed, then Segoe UI. Check the window against the [title bar guidance](https://learn.microsoft.com/en-us/windows/apps/design/basics/titlebar-design) and [typography guidance](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/typography).
- On Linux, check both left and right window controls, the space left to drag, the desktop font, and the menu at the narrowest size. See [GNOME header bars](https://developer.gnome.org/hig/patterns/containers/header-bars.html).
- Turn off animations in the desktop settings, switch back to Heion and try scrolling, switching Spaces and opening the command palette. Re-enable animations and verify that the saved speed returns. The non-Mac implementations use the [Settings portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html) and [Windows system parameters](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow).

## Try the native preview

Open the separate Heion Fjord app. Use Command-L on macOS or Control-L elsewhere, then choose Tabs or Actions. Type a few letters, change scope, and check that typing continues in the same field. Use the arrow keys to reach an item beyond the first seven. Press Enter to open it.

Try a search in History, Downloads, Tab Management and Settings. Escape clears a populated search field. In Tab Management, filter by Space before expanding the memory controls. Only duplicate tabs in the results count, and the first visible copy stays open.

Open Updates and click the picture to compare the two landscapes without changing the saved theme. Switch the app's appearance in Settings to see it across the whole window.

## Settings follow-up

[Read the Settings research](SETTINGS-RESEARCH.md) or [compare the two navigation maps](settings-map.html). The map explores 33 tasks. The [0.3 Settings guide](../SETTINGS.md) describes the implemented categories and shortcuts.
