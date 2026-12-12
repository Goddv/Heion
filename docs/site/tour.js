// The side-by-side tour: a scene switcher over a macOS and a Windows
// screenshot, and a lightbox to see either at full size.
(() => {
  const notes = {
    newtab: "Widgets over the Tidelight wallpaper, with the sidebar beside them.",
    web: "A website with the sidebar docked, in the light theme.",
    grid: "The light New Tab on the dotted grid.",
    settings: "Settings, the same pages on every system.",
  };
  const platforms = { mac: "macOS", win: "Windows 11" };
  const tabs = [...document.querySelectorAll(".scenes [role=tab]")];
  const devices = [...document.querySelectorAll(".stage .device")];
  const note = document.getElementById("scene-note");
  const lightbox = document.getElementById("lightbox");
  const big = lightbox.querySelector("img");

  // Warm the cache so switching never shows a blank frame.
  for (const scene of Object.keys(notes)) {
    for (const platform of Object.keys(platforms)) {
      new Image().src = `site/${platform}-${scene}.webp`;
    }
  }

  function show(tab, focus) {
    const scene = tab.dataset.scene;
    for (const other of tabs) {
      const on = other === tab;
      other.setAttribute("aria-selected", on);
      other.tabIndex = on ? 0 : -1;
    }
    for (const device of devices) {
      const img = device.querySelector("img");
      const platform = device.dataset.platform;
      device.classList.add("swapping");
      const next = new Image();
      next.src = `site/${platform}-${scene}.webp`;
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
