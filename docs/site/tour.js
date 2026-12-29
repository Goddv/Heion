// Both tours work as static pages with ordinary image links before this script loads.
(() => {
  const scheme = matchMedia("(prefers-color-scheme: dark)");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const theme = document.querySelector(".theme");
  const tabs = [...document.querySelectorAll(".scenes [role=tab]")];
  const panel = document.getElementById("tour-stage");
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
    horizon: "Switch themes to see the sun rise over the clouds or the aurora light up the night sky.",
    command: "Type “settings” to search the web, switch tabs or open Settings.",
    settings: "Choose a plain or tinted base and set the window material in Appearance.",
  };
  let scene = "newtab";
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
    const name = { newtab: time, horizon: `horizon-${time}` }[scene] ?? scene;
    const descriptions = {
      newtab: `The Fjord landscape by ${name} on New Tab beside Heion’s sidebar.`,
      horizon: dark
        ? "The aurora above Earth on Heion’s New Tab page."
        : "Sunrise over the ocean and clouds behind the clock and search field in Heion.",
      command: "The command bar shows web search, a matching Settings tab and the Open Settings action.",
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
  }

  document.querySelector(".scenes").hidden = false;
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
    if (!archive && (scene === "newtab" || scene === "horizon")) paint();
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
