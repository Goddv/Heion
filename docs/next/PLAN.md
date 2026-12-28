# Heion Afterglow

An experimental interface based on heion-v0.2.9.3. Keep the release and its update channels separate. The experiment lives in the shared heion/next-ui worktree.

## Design brief

Keep Heion recognisable with its two light bars, vertical tabs, independent spaces and a broad view of the web. Bring the cyan and iris of the icon into the window. Give the active page a distinct silhouette, let inactive rows recede, and make the controls feel like one instrument. Reserve the strongest image and the most motion for New Tab. A site should always have the user's attention when it is open.

## Sequence

1. Draw two directions at the same size. Compare a quiet, luminous sidebar beside a landscape with a compact, higher contrast treatment. Include light and dark, a long tab title, audio, a command search and a narrow window. Use fictional history in samples.
2. Build an interactive prototype. Test how quickly the current tab can be found, whether the page edge stays quiet and how clearly the address and workspace read. Check the motion with and without animation. Record a choice before editing the native app.
3. Coordinate the sidebar, address bar, tabs, tools, page frame and command bar with the New Tab image and clock. Keep existing controls, privacy cues, themes, layouts, keyboard shortcuts, translation, wallpaper and widget options.
4. Implement in native Rust and egui. Animate changes in selection, command focus and pointer feedback with a common clock, limited to the controls that changed. Keep hit regions still and use the user's reduced motion setting. Make the experiment runnable with its own profile.
5. Check native builds in both appearances, at narrow widths, with and without motion, on real pages and internal views. Revisit results side by side with the mockups. Capture the actual result and package it for testing. Leave the branch available for review.
