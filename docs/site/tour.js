// Both tours work as static pages with ordinary image links before this script loads.
(() => {
  const scheme = matchMedia("(prefers-color-scheme: dark)");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const theme = document.querySelector(".theme");
  const tabs = [...document.querySelectorAll('[role=tab][aria-controls="tour-stage"]')];
  const panel = document.getElementById("tour-stage");
  const focusPreview = panel.hasAttribute("data-focus-preview");
  const extensionsPreview = panel.hasAttribute("data-extensions-preview");
  const note = document.getElementById("scene-note");
  const archive = document.body.classList.contains("archive");
  const platforms = { mac: "macOS", linux: "Linux", win: "Windows 11" };
  const notes = archive ? {
    newtab: "New Tab on the dotted grid, with the sidebar of Spaces beside it.",
    command: "Open the command bar, then type > to find actions.",
    spaces: "Switch Spaces and hide or show the sidebar.",
    split: "Browse two pages side by side, then return to one.",
    quiet: "Quiet Mode puts the article in a reading view.",
  } : {
    newtab: "Switch themes to see the Fjord landscape by day or night.",
    updates: extensionsPreview
      ? "In Heion 0.3.2, try Extensions and Streaming video in Updates. Both examples work offline."
      : focusPreview
        ? "In Heion 0.3.1, open Updates and try Focus with Tab and the arrow keys. Explore Tab memory, Camera & mic and Protection offline."
        : "In Heion 0.3.0, mix two sample tabs in Updates. Try the sound controls below.",
    command: "Try a tab name, then press Enter or pick a result.",
    settings: "Choose a plain or tinted base and set the window material in Appearance.",
  };
  let scene = archive ? "newtab" : "command";
  const finder = panel.querySelector(".finder");
  let dark = scheme.matches;
  let revision = 0;
  let enlarged = null;

  function picture(link) {
    if (archive) {
      const platform = link.closest("figure").dataset.platform;
      const still = scene !== "newtab" && reduced.matches;
      return {
        src: `${platform}-${scene}${still ? "-still" : ""}.webp`,
        alt: `Heion 0.2 on ${platforms[platform]}. ${notes[scene]}`,
      };
    }
    const time = dark ? "night" : "day";
    if (extensionsPreview && scene === "updates") {
      return {
        src: "site/fjord-extensions-" + time + ".webp",
        alt: "The Extensions demo in Heion Updates, with a sample article and a Hide comments button.",
      };
    }
    if (focusPreview && scene === "updates") {
      return {
        src: `site/fjord-focus-${time}.webp`,
        alt: "The Focus demo in Heion Updates, with a movable sidebar handle and a link to Tab Management.",
      };
    }
    const name = scene === "newtab" || scene === "command" ? time : scene;
    const descriptions = {
      newtab: `The Fjord landscape by ${name} on New Tab beside Heion’s sidebar.`,
      command: "The sidebar of the Studio Space beside a new tab in Heion.",
      updates: "Interactive Updates page with individual volume sliders for Rain and Chimes.",
      settings: "Appearance in dark mode, with a profile and eight Settings categories in the sidebar.",
    };
    return { src: `site/fjord-${name}.webp`, alt: descriptions[scene] };
  }

  const links = [...panel.querySelectorAll(".zoom")];
  const dialog = document.getElementById("lightbox");
  const large = dialog.querySelector("img");
  function paint() {
    // When users move quickly across tabs, a slower image must never win.
    const current = ++revision;
    note.textContent = notes[scene];
    if (finder) finder.hidden = scene !== "command";
    for (const link of links) {
      const img = link.querySelector("img");
      const { src, alt } = picture(link);
      const replace = () => {
        if (current !== revision) return;
        link.querySelector("source")?.remove();
        img.src = link.href = src;
        img.alt = alt;
        if (dialog.open && enlarged === link) {
          large.src = src;
          large.alt = alt;
        }
      };
      if (img.currentSrc === new URL(src, document.baseURI).href) {
        replace();
      } else {
        const next = new Image();
        next.onload = () => {
          replace();
          if (current === revision && !reduced.matches && img.animate) {
            img.animate([{ opacity: 0.65 }, { opacity: 1 }], { duration: 230 });
          }
        };
        next.onerror = () => {
          if (current === revision) note.textContent = "Couldn’t load the new picture. Try another view.";
        };
        next.src = src;
      }
    }
  }

  function show(tab) {
    scene = tab.dataset.scene;
    for (const other of tabs) {
      const on = other === tab;
      other.setAttribute("aria-selected", on);
      other.tabIndex = on ? 0 : -1;
    }
    panel.setAttribute("aria-labelledby", tab.id);
    paint();
    if (finder && scene === "command") {
      const field = finder.querySelector("input");
      field.value = "";
      field.dispatchEvent(new Event("input"));
    }
  }

  if (finder) {
    const field = finder.querySelector("input");
    const rows = [...finder.querySelectorAll("[data-target]")];
    const empty = finder.querySelector("[role=status]");
    const matches = finder.querySelector(".matches");
    matches.id = "finder-choices";
    matches.setAttribute("role", "listbox");
    matches.setAttribute("aria-label", "Sample tabs");
    field.setAttribute("role", "combobox");
    field.setAttribute("aria-controls", matches.id);
    field.setAttribute("aria-expanded", "true");
    for (const row of rows) {
      row.id = "result-" + row.dataset.target;
      row.setAttribute("role", "option");
      row.tabIndex = -1;
    }
    let index = 0;
    let visible = rows;

    function select(i) {
      index = i;
      for (const row of rows) row.setAttribute("aria-selected", row === visible[index]);
      if (visible[index]) field.setAttribute("aria-activedescendant", visible[index].id);
      else field.removeAttribute("aria-activedescendant");
    }
    function openScene(id) {
      const tab = document.getElementById(id);
      show(tab);
      tab.focus({ preventScroll: true });
    }
    field.addEventListener("input", () => {
      const text = field.value.trim().toLowerCase();
      for (const row of rows) row.hidden = !row.textContent.toLowerCase().includes(text);
      visible = rows.filter(row => !row.hidden);
      empty.hidden = visible.length > 0;
      select(0);
    });
    field.addEventListener("keydown", event => {
      if (event.isComposing || !visible.length) return;
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        const step = event.key === "ArrowDown" ? 1 : -1;
        select((index + step + visible.length) % visible.length);
      }
      if (event.key === "Enter") openScene(visible[index].dataset.target);
    });
    finder.addEventListener("keydown", event => {
      if (event.key === "Escape" && !field.value) openScene("newtab");
    });
    for (const row of rows) {
      row.addEventListener("click", () => openScene(row.dataset.target));
      row.addEventListener("focus", () => select(visible.indexOf(row)));
    }
    finder.querySelector(".finder-head button").addEventListener("click", () => openScene("newtab"));
    select(0);
  }

  tabs[0].closest(".scenes").hidden = false;
  document.querySelector('a[href="#tour"]')?.addEventListener("click", () => {
    show(document.getElementById("command"));
  });
  tabs.forEach(tab => tab.addEventListener("click", () => show(tab)));
  for (const list of document.querySelectorAll("[role=tablist]")) {
    const choices = [...list.querySelectorAll("[role=tab]")];
    list.addEventListener("keydown", event => {
      const index = choices.indexOf(event.target);
      if (index < 0) return;
      const next = {
        ArrowRight: (index + 1) % choices.length,
        ArrowLeft: (index + choices.length - 1) % choices.length,
        Home: 0,
        End: choices.length - 1,
      }[event.key];
      if (next === undefined) return;
      event.preventDefault();
      choices[next].focus();
      choices[next].click();
    });
  }

  function applyTheme(useDark) {
    dark = useDark;
    document.documentElement.dataset.theme = dark ? "dark" : "light";
    document.dispatchEvent(new Event("heion-theme"));
    const action = dark ? "Switch to light mode" : "Switch to dark mode";
    theme.title = action;
    theme.setAttribute("aria-label", action);
    if (!archive && (scene === "newtab" || scene === "command" || ((focusPreview || extensionsPreview) && scene === "updates"))) paint();
  }
  theme.hidden = false;
  theme.addEventListener("click", () => applyTheme(!dark));
  scheme.addEventListener("change", () => applyTheme(scheme.matches));
  applyTheme(dark);
  if (archive) {
    paint();
    reduced.addEventListener("change", paint);
  }

  for (const link of document.querySelectorAll(".zoom")) {
    link.addEventListener("click", (event) => {
      if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey || !dialog.showModal) return;
      event.preventDefault();
      large.src = link.href;
      large.alt = link.querySelector("img").alt;
      enlarged = link;
      dialog.showModal();
    });
  }
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) dialog.close();
  });
  dialog.addEventListener("close", () => {
    enlarged = null;
    large.removeAttribute("src");
  });
})();
