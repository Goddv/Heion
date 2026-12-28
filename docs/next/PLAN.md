# Heion Fjord

An experimental interface based on heion-v0.2.9.3. Keep the release and its update channels separate. The experiment lives in the shared heion/next-ui worktree.

## Design brief

Keep Heion recognisable with its two light bars, vertical tabs, independent spaces and a broad view of the web. Bring the cyan and iris of the icon into the window. Give the active page a distinct silhouette, let inactive rows recede, and make the controls feel like one instrument. Reserve the strongest image and the most motion for New Tab. A site should always have the user's attention when it is open.

## Sequence

1. Draw two directions at the same size. Compare a quiet, luminous sidebar beside a landscape with a compact, higher contrast treatment. Include light and dark, a long tab title, audio, a command search and a narrow window. Use fictional history in samples.
2. Build an interactive prototype. Test how quickly the current tab can be found, whether the page edge stays quiet and how clearly the address and workspace read. Check the motion with and without animation. Record a choice before editing the native app.
3. Coordinate the sidebar, address bar, tabs, tools, page frame and command bar with the New Tab image and clock. Keep existing controls, privacy cues, themes, layouts, keyboard shortcuts, translation, wallpaper and widget options.
4. Implement in native Rust and egui. Animate changes in selection, command focus and pointer feedback with a common clock, limited to the controls that changed. Keep hit regions still and use the user's reduced motion setting. Make the experiment runnable with its own profile.
5. Check native builds in both appearances, at narrow widths, with and without motion, on real pages and internal views. Revisit results side by side with the mockups. Capture the actual result and package it for testing. Leave the branch available for review.

## Choice after prototyping

[The first Stitch study](https://stitch.withgoogle.com/projects/6966715759239884205) leaves generous room around the tabs. Its clock lands on the high contrast skyline. Move that group into the open sky, roughly a third of the way down. The light study needs deep blue text and a bright search surface. Use the paired glacial scenes in this directory's [interactive study](index.html). Both images were created for Heion and are bundled locally.

The expanded sidebar wins for daily work. A narrow rail fits windows under pressure but hides the meaning of repeated icons. Keep it as a choice. Use a single selected row with a short luminous edge, unboxed background tabs, a small dimensional space marker, soft corners and a grounded tool shelf. Keep the system window buttons and site identity untouched.

In the study, use the bottom-right buttons for light and compact modes. Click a tab, search with Command-K or Control-K, then press Enter or Escape. Those interactions change a fictional tab list over a fixed landscape so that the chrome can be compared on the same background. The browser keeps real web search, page navigation and its own shortcuts.

## Preview name

Fjord is the name of the experiment and the new landscape. Afterglow was the working title. The earlier wallpaper of that name remains available and keeps its saved identity.
