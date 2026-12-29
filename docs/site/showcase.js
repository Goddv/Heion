(() => {
  const panel = document.getElementById("versions");
  const controls = document.querySelector("#compare .scenes");
  const tabs = [...controls.querySelectorAll("[data-view]")];
  const frames = [...panel.querySelectorAll("figure")];
  const captions = {
    appearance: frames.map(frame => frame.querySelector("figcaption").textContent),
    tabs: [
      "Tab search opened in its own panel. Type “field” to see matches across Spaces.",
      "Open tabs, web search and browser actions share the command bar. Switch modes without closing it.",
    ],
    spaces: [
      "The arrows beside Studio stepped through Spaces. The address field sat above the tab list.",
      "Open Studio to see every Space by name and colour. The address bar moves above the page when there’s room.",
    ],
    manager: [
      "Tab Management combined memory totals, sleep preferences and a grid of cards. Each card had its own Go to Tab button.",
      "A compact list puts search and filters first. Show just the tabs playing audio, or check which ones are asleep.",
    ],
    newtab: [
      "The clock and search field sat over Horizon. New Tab followed the list of open tabs.",
      "The Space colour lights the aurora and its reflection. New Tab stays at the bottom of the sidebar as you scroll.",
    ],
  };

  let selection = 0;
  async function compare(tab) {
    const view = tab.dataset.view;
    const request = ++selection;
    const images = ["0293", "030"].map(version => {
      const image = new Image();
      image.src = `site/${view}-${version}.webp`;
      return image;
    });
    // Switch the pair together, even on a slow connection.
    panel.setAttribute("aria-busy", "true");
    try {
      await Promise.all(images.map(image => image.decode()));
    } catch {
      if (request === selection) {
        panel.removeAttribute("aria-busy");
        document.getElementById("compare-error").hidden = false;
      }
      return;
    }
    if (request !== selection) return;
    document.getElementById("compare-error").hidden = true;
    for (const other of tabs) {
      other.setAttribute("aria-selected", other === tab);
      other.tabIndex = other === tab ? 0 : -1;
    }
    panel.setAttribute("aria-labelledby", tab.id);
    frames.forEach((frame, i) => {
      const image = frame.querySelector("img");
      image.src = frame.querySelector("a").href = images[i].src;
      image.alt = `Enlarge ${tab.textContent} in Heion ${i ? "0.3" : "0.2.9.3"}`;
      frame.querySelector("figcaption").textContent = captions[view][i];
    });
    panel.removeAttribute("aria-busy");
    if (panel.animate && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
      panel.animate([{ opacity: .6, transform: "translateY(5px)" }, { opacity: 1, transform: "none" }], {
        duration: 260, easing: "ease-out",
      });
    }
  }
  for (const tab of tabs) tab.addEventListener("click", () => compare(tab));
  controls.hidden = false;

  const preview = document.querySelector(".motion-link");
  const modal = document.getElementById("motion-clip");
  const clip = modal.querySelector("video");
  // Some Linux builds ship VP9 without an H.264 decoder. Keep the link
  // and the player on the same format, including after a desktop switch.
  const extension = !clip.canPlayType('video/mp4; codecs="avc1.640028"') &&
    clip.canPlayType('video/webm; codecs="vp9"') ? ".webm" : ".mp4";
  function playRecording(player, link) {
    // Assign the source only on request. Servo needs preload enabled
    // when the source changes in the same click that starts playback.
    player.preload = "auto";
    player.src = link.href;
    return player.play();
  }
  preview.href = preview.href.replace(/\.mp4$/, extension);
  preview.addEventListener("click", event => {
    if (!modal.showModal || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
    event.preventDefault();
    modal.showModal();
    playRecording(clip, preview).catch(() => { /* Keep native controls for browsers that limit playback. */ });
  });
  modal.addEventListener("close", () => clip.pause());
  modal.addEventListener("click", event => {
    if (event.target === modal) modal.close();
  });

  const desktop = document.getElementById("desktops");
  const options = desktop.querySelector(".options");
  const video = desktop.querySelector("video");
  const start = desktop.querySelector(".recording button");
  const link = desktop.querySelector("figcaption a");
  link.href = link.href.replace(/\.mp4$/, extension);

  function poster() {
    start.hidden = false;
    video.controls = false;
  }
  start.addEventListener("click", async () => {
    start.hidden = true;
    try {
      await playRecording(video, link);
    } catch {
      // Switching platforms may cancel a pending play request.
      if (video.error) link.focus();
    } finally {
      // Attach controls once playback settles. Switching platforms or
      // reaching the end restores the poster and its own play button.
      if (start.hidden) {
        video.controls = true;
        if (document.activeElement === document.body) video.focus({ preventScroll: true });
      }
    }
  });
  for (const button of options.querySelectorAll("button")) {
    button.addEventListener("click", () => {
      if (button.getAttribute("aria-pressed") === "true") return;
      for (const item of options.querySelectorAll("button")) item.setAttribute("aria-pressed", item === button);
      video.pause();
      video.removeAttribute("src");
      video.load();
      const clip = `site/spaces-${button.value}`;
      video.poster = clip + ".webp";
      link.href = clip + extension;
      video.setAttribute("aria-label", `Switch Spaces and find a tab on ${button.textContent} in light and dark mode`);
      desktop.querySelector("kbd").textContent = button.value === "macos" ? "⇧⌘A" : "Ctrl+Shift+A";
      poster();
    });
  }
  video.addEventListener("ended", () => {
    // Without its controls the video can't keep the keyboard focus.
    const focused = document.activeElement === video;
    poster();
    if (focused) start.focus({ preventScroll: true });
  });
  if ("IntersectionObserver" in window) {
    new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) video.pause();
    }).observe(video);
  }
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      video.pause();
      clip.pause();
    }
  });
  options.hidden = false;
  poster();
})();
