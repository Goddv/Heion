// The side-by-side tour: a scene switcher over a macOS, a Linux and a Windows
// screenshot, and a lightbox to see one at full size.
(() => {
  const notes = {
    newtab: "New Tab on the dotted grid, with the sidebar of Spaces beside it.",
    command: "The command bar: search as you type, or type > for actions.",
    spaces: "Move to the next Space and back, then hide and show the sidebar.",
    split: "Split View: two pages side by side, then back to one.",
    quiet: "Quiet Mode: just the article, in a calm reading view.",
  };
  const platforms = { mac: "macOS", linux: "Linux", win: "Windows 11" };
  // Everything but New Tab is an animation. With reduced motion asked for,
  // show a still frame of it instead.
  const still = matchMedia("(prefers-reduced-motion: reduce)");
  const source = (platform, scene) =>
    scene === "newtab" || !still.matches
      ? `site/${platform}-${scene}.webp`
      : `site/${platform}-${scene}-still.webp`;
  const scenes = document.querySelector(".scenes");
  const pill = scenes.querySelector(".scene-pill");
  const tabs = [...scenes.querySelectorAll("[role=tab]")];
  const devices = [...document.querySelectorAll(".stage .device")];
  const note = document.getElementById("scene-note");
  const lightbox = document.getElementById("lightbox");
  const big = lightbox.querySelector("img");

  // Warm the cache with the small stills, so switching never shows a blank
  // frame. The animations load when their scene is picked.
  for (const scene of Object.keys(notes)) {
    for (const platform of Object.keys(platforms)) {
      new Image().src = scene === "newtab"
        ? `site/${platform}-${scene}.webp`
        : `site/${platform}-${scene}-still.webp`;
    }
  }

  function movePill(slide) {
    const tab = tabs.find((tab) => tab.getAttribute("aria-selected") === "true");
    pill.classList.toggle("sliding", slide);
    pill.style.transform = `translate(${tab.offsetLeft}px, ${tab.offsetTop}px)`;
    pill.style.width = `${tab.offsetWidth}px`;
    pill.style.height = `${tab.offsetHeight}px`;
  }
  new ResizeObserver(() => movePill(false)).observe(scenes);

  function show(tab, focus) {
    const scene = tab.dataset.scene;
    for (const other of tabs) {
      const on = other === tab;
      other.setAttribute("aria-selected", on);
      other.tabIndex = on ? 0 : -1;
    }
    movePill(true);
    for (const device of devices) {
      const img = device.querySelector("img");
      const platform = device.dataset.platform;
      device.classList.add("swapping");
      const next = new Image();
      next.src = source(platform, scene);
      next.decode().catch(() => {}).finally(() => {
        img.src = next.src;
        img.alt = `Heion on ${platforms[platform]}: ${notes[scene]}`;
        device.classList.remove("swapping");
      });
    }
    note.textContent = notes[scene];
    if (focus) tab.focus();
  }

  tabs.forEach((tab, index) => {
    tab.addEventListener("click", () => show(tab));
    tab.addEventListener("keydown", (event) => {
      const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
      if (!step) return;
      event.preventDefault();
      show(tabs[(index + step + tabs.length) % tabs.length], true);
    });
  });
  show(tabs[0]);

  for (const device of devices) {
    const button = device.querySelector(".zoom");
    const img = device.querySelector("img");
    button.addEventListener("click", () => {
      big.src = img.src;
      big.alt = img.alt;
      lightbox.showModal();
    });
    // A gentle tilt toward the pointer.
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
      button.addEventListener("pointermove", (event) => {
        const box = button.getBoundingClientRect();
        const x = (event.clientX - box.left) / box.width - 0.5;
        const y = (event.clientY - box.top) / box.height - 0.5;
        button.style.transform = `perspective(1400px) rotateY(${x * 5}deg) rotateX(${-y * 5}deg) translateY(-4px)`;
      });
      button.addEventListener("pointerleave", () => {
        button.style.transform = "";
      });
    }
  }
  lightbox.addEventListener("click", (event) => {
    if (event.target === lightbox) lightbox.close();
  });
})();
