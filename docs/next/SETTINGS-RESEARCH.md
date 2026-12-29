# Finding a setting in Heion Fjord

The study below predates 0.3. See the [Settings guide](../SETTINGS.md) for the controls available in Fjord.

[Explore the original and proposed paths for 33 tasks](settings-map.html) · [Earlier visual concept](settings.html)

**Recommendation** — Keep Settings in a tab. Give each preference an address and a clear owner. Make search and shortcuts take people to the exact control. Then test eight categories with a separate profile entry before moving the controls.

A good first test is “I want my own website to open in every new tab.” Today, the person chooses Homepage under New Tab, then needs to know that the address is under General → Browsing. Put the choice, address and preview together. This gives a concrete test of the organisation without changing the saved preference or the new-tab engine.

## Scope and evidence

This is a design study of the Fjord code at `586740e` and the accompanying shared-control changes. It combines source tracing, local macOS appearance checks, browser documentation and desktop design guidance. The map is a local, read-only comparison. It uses plain-language tasks, representative paths and one shared set of English keywords. Group order in the map is illustrative. The proposed paths are hypotheses. No interviews, product telemetry, timing studies or participant tests were conducted.

The accompanying build changes how **Customise layout** opens after a search and how common actions look. The reorganisation, search index and safety changes below remain proposals.

## Where people can get stuck

| Task | Evidence in Heion | Consequence and proposed treatment |
| --- | --- | --- |
| Open a specific control | [Developer tools shortcut](../../src/events.rs#L877) and [Clear Browsing Data command](../../src/ui/command.rs#L1040) both open Privacy. [Their controls](../../src/ui/settings_page/privacy.rs#L78) are at opposite ends of that page. | Selecting the right section can still leave the intended control offscreen. Send each action to its own row, scroll it fully into view and focus it safely. |
| Find a password setting | [Search](../../src/ui/settings_page.rs#L680) checks all query words against the union of section name, card title and rendered content. “Passwords” alone matches the **Privacy & Passwords** section name. | Unrelated cards qualify. Present one result per matching task, with one optional category result. Use the same match for highlighting and navigation. |
| Look up a site | [The search probe](../../src/ui/settings_page.rs#L803) reads offscreen text shapes. [Login and permission rows](../../src/ui/settings_page/privacy.rs#L230) can include hosts and usernames. | A personal record can influence a global search and each probe can construct a long list. Only index static setting metadata. This code review found no evidence that passwords are sent anywhere or indexed in plain text. |
| Clear history | [History](../../src/ui/settings_page/history.rs#L14) exits early on Settings searches, skipping the clear action along with the intended exclusion of visits. [The action](../../src/actions.rs#L670) clears history, saved favicons, site security state and per-site zoom. | Keep visits private while making the command findable. Show its scope and ask before clearing. Compare with the [existing confirmation for browsing data](../../src/ui/settings_page/privacy.rs#L52). Investigate whether zoom should be independent before changing deletion semantics. |
| Open a favourite website in new tabs | [Open with](../../src/ui/settings_page/new_tab.rs#L11) and [Homepage address](../../src/ui/settings_page/general.rs#L34) live in separate categories. | Reveal the URL beside the choice, retain the previous value, offer a preview and explain when the built-in page will return. |
| Understand a still aerial | [Wallpaper preference](../../src/ui/settings_page/new_tab.rs#L32), [Motion](../../src/ui/settings_page/appearance.rs#L86) and [playback eligibility](../../src/newtab.rs#L776) are separate. | Distinguish loading, static choice, motion limits and background pause. Preserve the choice. Offer **Open Motion** when relevant. Never override reduced motion to make a preview move. |
| Change this Space’s colour | [Appearance](../../src/ui/settings_page/appearance.rs#L56) can edit either a fixed accent or a Space. The system option disappears while following the Space. There is also a [Spaces editor](../../src/ui/settings_page/sidebar_window.rs#L88). | Show an explicit source and the affected Space above the palette. Reuse the same editor in the Space menu. Keep the accent on controls and the Fjord aurora. Preserve original aerial colours and the existing glass treatment. |
| Stop accidental reloads | [Trackpad](../../src/ui/settings_page/sidebar_window.rs#L232) shows the pull-to-refresh hint conditionally. | Keep “pull to refresh” as an alias even when disabled or assigned differently. Show which gesture, if any, currently reloads. |
| Return to another Space | [Settings tabs](../../src/state.rs#L1623) belong to Spaces, while [query and category](../../src/state.rs#L462) live on the browser. | A different Settings tab can inherit the previous search. Keep temporary navigation state with the tab and clear it on close. Sharing a saved preference does not require sharing a search. |
| Use a narrow window | The [wide rail](../../src/ui/settings_page.rs#L79) requires 700 × 326 logical points of inner space. The [compact strip](../../src/ui/settings_page/rail.rs#L118) budgets nine 36-point icons and checks the longest label against the remainder. | Below 324 points even the icons need more room. Earlier than that, names disappear. Replace the strip with a labelled category picker, a visible Find field and a heading. Test the actual inner width after the browser sidebar opens. |

**Already corrected in this build.** [Customise layout](../../src/actions.rs#L862) now uses the directed Settings action, which clears a previous query before selecting Sidebar & Window. A normal open still resumes Settings. The next step is targeting the exact layout card when an old scroll position exists.

## What other products suggest

| Reference | Useful pattern for Fjord | Trade-off |
| --- | --- | --- |
| [Apple Settings guidance](https://developer.apple.com/design/human-interface-guidelines/settings) and [Safari Settings](https://support.apple.com/en-euro/guide/safari/ibrwcd8bc28e/27.0/mac/27) | Retain the app menu and Command–Comma. Keep the selected pane apparent. Safari gives websites their own home and puts related startup choices together. | Apple describes a separate settings window. Heion already has a Settings tab per Space. Keep that deliberate difference and avoid adding another gear to the toolbar. |
| [Firefox Settings](https://support.mozilla.org/en-US/kb/firefox-options-preferences-and-settings) | Home and startup, passwords and search are recognisable task families. Try giving passwords a clear destination. | Heion currently has one search-provider choice. It fits in General until the number of related choices warrants its own category. |
| [Vivaldi Settings](https://help.vivaldi.com/desktop/appearance-customization/settings/) | Search above categories, an optional all-settings view and a tab option demonstrate how a customisable browser can serve expert users. | A single long page would amplify Heion’s current search costs. Offer direct search across categories first. |
| [Chrome site permissions](https://support.google.com/chrome/answer/114662?hl=en-GB) | A permission can be reached from site information beside the address and from Settings. Reuse the same site identity and underlying action at both entry points. | A site-specific change needs a visible origin and any required reload. A browser-wide compatibility switch needs a different scope label. |
| [Microsoft app settings](https://learn.microsoft.com/en-us/windows/apps/design/app-settings/guidelines-for-app-settings) | Use one readable column of consistent rows, with optional subchoices disclosed where they apply. Keep About information together. | Avoid hiding the precondition for a disabled option. A visible explanation is more useful than an empty gap. |
| [GNOME navigation](https://developer.gnome.org/hig/guidelines/navigation.html) and [search](https://developer.gnome.org/hig/patterns/nav/search.html) | A labelled rail works for many peers. Update search while typing. Provide keyboard entry. | Preserve those labels in compact mode. A second row of moving icons has a different visual vocabulary from the desktop rail. |

These references show viable patterns. They do not establish which names Heion users will pick. The comparison below is the part to test.

## Proposed navigation

[Today’s nine sections](../../src/state.rs#L365) mix preferences, activity managers, account operations and product information. Keep the existing two-column structure in wide windows. Start the rail with Find, then the active profile and eight named destinations. Keep the active profile name and current Space distinguishable. Use the same order in the compact menu.

| Destination | Primary groups | Other entry points and limits |
| --- | --- | --- |
| **Profiles** above the rail | Switch, create, rename, remove, import/export bookmarks, restore defaults, erase this profile | [Switching](../../src/ui/settings_page/general.rs#L78) restarts Heion. Name the destination Space when importing bookmarks. Keep reset separate and confirmed. Omit the [unavailable Sync feature](../../src/ui/settings_page/general.rs#L380) from search and ordinary settings. |
| **General** | Search provider, language, trackpad gestures, saving files, Quiet Mode summaries where supported | Keep the [folder and prompt controls](../../src/ui/settings_page/downloads.rs#L13). Open download records in Downloads. Test whether frequent download users expect a separate category. |
| **Home & New Tab** | Open with, homepage URL, widgets, backdrop, wallpaper animation | Reuse the New Tab picker. Link from Updates to Backdrop and from stalled animation to Motion. Preserve both the last URL and the built-in page configuration. |
| **Appearance** | Theme, base, accent source, active Space colour, motion, page frame | The [page frame](../../src/ui/settings_page/sidebar_window.rs#L150) also belongs in layout customisation as a link. Show the frame preview against the selected theme. |
| **Tabs & Sidebar** | [Layout and navigation](../../src/ui/settings_page/layout.rs#L13), sidebar sections, tab display, material and sleep timer | Keep the three tools beside the Mac window buttons when they fit. Keep individual volume sliders on tabs. Link to [Tab Management](../../src/ui/tabs_page.rs) for duplicates and sleeping individual tabs. |
| **Privacy & Data** | Clear browsing data, clear history, sites with stored data | Link to History for individual visits. Search opens the appropriate choices with nothing deleted. Link from a site's data to its permissions. |
| **Passwords** | Saved logins, add and remove, local filter | No login names in the global index. Retain the existing password storage and authentication path. Keep “logins” as a search alias. |
| **Websites** | Site permissions, links opened by sites, compatibility, developer tools in Advanced | Existing site decisions and site information open the same editor. Keep the developer shortcut direct even if Advanced is collapsed. Explain when changes require reloading a page or restarting Heion. |
| **About & Updates** | Installed version, update status, update preferences when supported, release notes, engine and graphics details | Reuse the [capability checks](../../src/ui/settings_page/about.rs#L75) and keep the interactive [Updates page](../../src/ui/updates_page.rs). Manual builds need an explicit route to releases. |

**Two boundaries matter.** Distinguish the preference “where files go” from the activity “open yesterday’s download”. Distinguish the preference “when tabs sleep” from the command “sleep these tabs now”. Keep existing manager URLs, keyboard shortcuts, filtering and private-Space behaviour. Surface a clearly named shortcut from Settings, including in search.

### Alternatives worth comparing

- **Repair the current nine groups.** Lowest disruption. Choose this if changing the labels lowers first-choice success for familiar tasks. It still leaves the split homepage setup and the mixed Privacy section unless those are addressed individually.
- **Eight destinations and a profile entry.** Recommended for a trial. It brings related decisions together, reserves visible places for websites and passwords and avoids two full activity lists. It adds a navigation decision for users accustomed to Privacy & Passwords. Test Passwords as a subgroup of Privacy & Data if the separate destination proves too small.
- **A single searchable list.** Fast for people who know a label. Poor as the only way to browse when people know a symptom, when the list contains dynamic records or when a keyboard user needs to skip large sections. Offer a filtered task list, with the rail always available.

The most uncertain placements are bookmark import under Profiles versus Tabs & Sidebar, downloads under General versus a dedicated entry, and page frame under Appearance versus layout. Test each with neutral wording. Keep one editor and a second route where both expectations persist.

## Interaction model

### Give each task a stable target

1. Introduce a stable setting ID, for example `NewTabAnimation`, with one section, group and focusable row. Map shortcuts, command results, the address field and changelog actions to that target. Current [jump requests](../../src/ui/settings_page.rs#L193) carry translated card titles. Changing language or using two similar titles should leave the target intact.
2. Resolve `heion://settings` by exact host before parsing approved paths. Current [internal routing](../../src/actions.rs#L253) tests the entire address for words such as `downloads`, `history` and `newtab`. Simply adding `heion://settings/history` would dispatch to History. Keep existing manager addresses working and provide a safe Settings fallback for unknown paths. Treat paths as navigation only.
3. On explicit navigation, find the Settings tab in the current Space, preserve a Back destination, clear a stale filter, expand the relevant group and scroll the row below the header. Focus the field or a safe heading. A key held during transition must never activate a confirmation. Plain Settings opens where the user left it.
4. Keep query, destination, scroll position and Back state per Settings tab, transiently. Clear local record searches on profile change or tab close. Avoid writing queries, usernames, site names and file paths into addresses, session restore or analytics.

### Search tasks without rendering the forms

Use a small table of stable IDs, translation keys for titles and aliases, category, group, scope, capability and target. Build search terms when the language or available features change. Search those terms while typing. The table should contain no runtime records. Draw a compact result listing title, path and optionally a reason a choice is disabled. Render a form only at its destination.

Rank exact title or alias first, then title prefix, then matches covering all terms in a single task. Put a category match on one line beneath task matches. Tie-break in navigation order. Normalise case, whitespace and equivalent punctuation, support local spellings and exercise Japanese input composition. Reuse label keys from [the existing catalogues](../../heion-core/locales/en-US.ftl) and localise aliases independently.

| Query to test | Intended first destination | Behaviour worth checking |
| --- | --- | --- |
| wallpaper, aerial, background | Home & New Tab → Backdrop | No download on selection of a result. Only show eligible sources. |
| motion, stop animations | Appearance → Motion | Link to wallpaper motion and explain any parent restriction. |
| downloads, save location | General → Saving files | A separately labelled result opens the Downloads manager. |
| passwords, saved logins | Passwords → Saved logins | Global results do not depend on stored accounts. |
| clear history | Privacy & Data → Clear history | Explain the effects, disable when empty and require confirmation. |
| site zoom | Current zoom controls or a clearly marked related explanation | No dedicated zoom editor is assumed. Never rank a destructive clear action as the way to change zoom. |
| pull to refresh | General → Trackpad gestures | Findable even when the selected gesture no longer reloads. |
| idle tabs | Tabs & Sidebar → Tab sleep | Distinguish the timer from sleeping individual tabs now. |

The interactive map includes **site zoom** to expose the current clear-history side effect. Its keyword matching is for comparing paths. It is not a proposed ranking system.

### Make scope and availability visible

- Use the profile name where an irreversible action applies, **This Space** with its name beside the palette, the actual origin on a permission row and **This device** for machine-specific capabilities. State whether a restart or reload is needed before the change.
- Explain a reversible dependency in place. Example copy for a retained wallpaper choice is “Animation is paused while Motion is off.” Follow with **Open Motion**. Keep the selected still. Avoid treating a stalled download and a paused wallpaper as the same state.
- Omit a feature that cannot exist on the device. Examples include [Mac aerials](../../src/ui/backdrops.rs#L181) and [Quiet Mode summaries](../../src/ui/settings_page/privacy.rs#L96) on unsupported systems. Respect the [sidebar material conditions](../../src/ui/settings_page/sidebar_window.rs#L17) and [Card-only gap outside Windows](../../src/ui/settings_page/sidebar_window.rs#L181). When a deep link targets an unavailable choice, explain why and offer the nearest relevant section.
- Keep visible, text-labelled focus and selection states. Use [the shared controls](../../src/widgets.rs#L149) for icon, label, hover, pressed, disabled and focus styling. Reserve the active accent for the leading action. Wrap translated labels and place the control below its explanation before clipping either. Use immediate transitions with reduced motion.

### Layout and keyboard

Use a single scrollable content column with the existing 216-point rail when both fit. In compact mode show the selected category in a full-width menu. Replace the row of [jump chips](../../src/ui/settings_page.rs#L285) with one “In this section” menu if the chips would wrap across multiple lines. Avoid a fixed inner scroll area within a card. Keep labels visible without hovering.

Command/Control-F should focus Find, arrows should move through results, Enter should reveal a destination, Escape should clear the filter, and Back should restore the result and scroll position. Avoid intercepting keys during text composition. Preserve modal focus and restore it to the invoker on dismissal. A screen reader should hear the setting name, current value and any relevant scope or restriction.

Use [W3C focus order](https://www.w3.org/WAI/WCAG22/Understanding/focus-order.html), [focus visibility under overlays](https://www.w3.org/WAI/WCAG22/Understanding/focus-not-obscured-minimum) and [target size](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum) as review references. The web target-size minimum is 24 × 24 CSS pixels with exceptions. Heion uses native logical points. Aim for 32–40 point rows, measure actual hit rectangles and keep the entire focus ring visible below the fixed header.

## Rollout and test plan

| Priority | Deliverable | Acceptance check |
| --- | --- | --- |
| 1 · Navigation and safety | Add exact targets to the existing categories, isolate temporary tab state and review both clear flows. | Start with a stale query in one Space and another page scrolled to the bottom in a second Space. Each shortcut reveals its own row. Back restores the query. No key or click navigates and clears data in the same gesture. |
| 2 · Search and compact mode | Introduce the translated task index and labelled compact picker. Keep destinations in their current groups while evaluating search independently. | Populate disposable profiles with synthetic logins, sites, history and downloads. Results for neutral queries stay identical with zero and 1,000 records. No record-specific term matches globally. Check all six shipped catalogues. |
| 3 · Trial regrouping | Reuse existing controls under the proposed headings. Move Home first, then split Privacy, then combine About and Updates. Preserve old entry points as redirects. | Compare task success to the repaired baseline. Verify existing profiles retain values, Space colours, sidebar order and sleep policy. No data migration is needed for a view-only move. |
| 4 · Platform review | Check keyboard, screen readers, scaling, motion, platform capabilities and updater states. | Exercise light and dark, system and Space accents, reduced motion, narrow windows and split view. On macOS, Windows and Linux test the release configuration as well as manual builds. Keep shipping controls when a proposed change fails. |

### How to validate the names

Use a [tree test](https://www.nngroup.com/articles/tree-testing/) to isolate category names from styling. Give each person one tree, vary task order and withhold the other design until the end. Use separate groups for the two trees or counterbalance the order and separate repeated tasks. Include people familiar with Heion and people coming from other browsers. A small moderated pilot can uncover confusing words. It cannot establish a population-wide win.

| Prompt for the participant | Observe |
| --- | --- |
| “I want my team’s website each time I open another tab.” | Can they set both the destination and its address without leaving the category? |
| “This picture moved yesterday. I still want it, but it’s stopped.” | Can they distinguish a paused movie, a disabled preference and a system limit? |
| “Only my Work space should turn orange.” | Do they change a single Space or the shared accent? Can they predict which changes? |
| “I want a folder picker every time I save something.” | Do they look in General or for Downloads? Do they end up browsing files? |
| “A website should ask again before it uses my microphone.” | Do they find the site decision and know when a reload is needed? |
| “I want to remove my list of visited pages. Will anything else change?” | Can they predict the scope and cancel safely? Use only a disposable profile. |
| “Stop unused pages taking memory after a while.” | Do they find the automatic timer or only the one-time sleep command? |

Record first choice, completion without backtracking, time to the correct control, wrong-scope edits and successful cancellation. Then repeat in a working prototype with search, keyboard and contextual links enabled. Measure search separately using first-result relevance, empty results and time to the first painted result with small and large synthetic profiles. Keep this study opt-in and local. Do not collect real queries or browsing records.

**Decision criteria for the trial.** No destructive action without confirmation, no wrong-profile operation, no clipped or unreachable focus targets. Require exact task labels and translated aliases in the test set to resolve correctly. Compare direct completion and time by task against the repaired baseline. Investigate individual regressions even if the average improves. If both locations attract a substantial share of first choices, add a contextual route before adding a duplicate setting.

### Verification completed for this study

The comparison page was exercised in headless Chromium at 320, 740, 741 and 1024 CSS pixels across light and dark appearances. The check traversed all 33 tasks in each layout, tested the category picker, a related-setting link, example queries, empty results, Command-F, Escape and layout switching. These checks cover the comparison document. A native usability trial and cross-platform validation of the proposed organisation are still needed.
