// The release examples change only this page. No settings or audio leave the browser.
(() => {
  // The keyboard behavior for all tab lists lives in tour.js.
  function enableTopics(section, changed) {
    const topics = section.querySelector(".topics");
    const tabs = [...topics.querySelectorAll("[role=tab]")];
    function show(tab) {
      for (const item of tabs) {
        const selected = tab === item;
        item.setAttribute("aria-selected", selected);
        item.tabIndex = selected ? 0 : -1;
        document.getElementById(item.getAttribute("aria-controls")).hidden = !selected;
      }
      changed?.();
    }
    function followLink() {
      const tab = tabs.find(item => item.dataset.link === location.hash.slice(1));
      if (tab) show(tab);
    }
    for (const tab of tabs) {
      tab.addEventListener("click", () => {
        show(tab);
        const hash = "#" + tab.dataset.link;
        if (location.hash !== hash) history.pushState(null, "", hash);
      });
    }
    window.addEventListener("hashchange", followLink);
    show(tabs[0]);
    followLink();
    topics.hidden = false;
    section.classList.add("ready");
  }

  const base = document.getElementById("base-demo");
  const sky = document.getElementById("sky-demo");
  const audio = document.getElementById("audio-demo");
  const comparison = sky.querySelector(".comparison");
  const divider = comparison.querySelector("input");
  const views = sky.querySelectorAll(".options button");
  function compare() {
    const night = divider.valueAsNumber;
    const edge = night === 0 || night === 100;
    comparison.style.setProperty("--split", night + "%");
    divider.setAttribute("aria-valuetext", `${night}% night, ${100 - night}% sunrise`);
    for (const button of views) {
      button.setAttribute("aria-pressed", button.value === (edge ? divider.value : divider.defaultValue));
    }
  }
  divider.addEventListener("input", () => {
    comparison.classList.remove("snapping");
    compare();
  });
  for (const button of views) {
    button.addEventListener("click", () => {
      comparison.classList.add("snapping");
      divider.value = button.value;
      compare();
    });
  }
  compare();

  const bases = base.querySelectorAll(".options button");
  const desktop = base.querySelector("select");
  const shot = base.querySelector(".zoom");
  const image = shot.querySelector("img");
  function showBase() {
    const chosen = base.querySelector("[aria-pressed=true]");
    const theme = document.documentElement.dataset.theme;
    const platform = desktop.selectedOptions[0].text;
    const linux = desktop.value === "linux";
    shot.classList.toggle("linux", linux);
    image.width = linux ? 1200 : 2400;
    image.height = linux ? 840 : 1600;
    image.alt = `${chosen.textContent.trim()} with Match window in ${theme} mode on ${platform}.`;
    image.src = shot.href = `site/${desktop.value}-${chosen.value}-${theme}.webp`;
  }
  for (const button of bases) {
    button.addEventListener("click", () => {
      for (const item of bases) item.setAttribute("aria-pressed", item === button);
      showBase();
    });
  }
  desktop.addEventListener("change", showBase);
  document.addEventListener("heion-theme", () => {
    if (!base.hidden) showBase();
  });

  // Like a Heion tab, the first press opens the slider, the next toggles mute.
  const tracks = [...audio.querySelectorAll(".track")].map(row => ({
    row,
    name: row.dataset.track,
    button: row.querySelector("button"),
    input: row.querySelector("input"),
    level: row.querySelector("input").valueAsNumber,
  }));
  function refresh(track) {
    const { row, input, button, name } = track;
    const level = input.valueAsNumber;
    if (level) track.level = level;
    row.classList.toggle("active", !input.hidden);
    // Attributes, because Heion doesn't apply display rules to parts of an SVG.
    button.querySelector(".waves").setAttribute("display", level ? "inline" : "none");
    button.querySelector(".silent").setAttribute("display", level ? "none" : "inline");
    const action = input.hidden ? "Adjust volume for" : level ? "Mute" : "Unmute";
    button.title = `${action} ${name} · ${level}%`;
    button.setAttribute("aria-label", button.title);
    input.setAttribute("aria-valuetext", level + "%");
    if (track.gain) track.gain.gain.setTargetAtTime(level / 100, context.currentTime, .02);
  }
  for (const track of tracks) {
    refresh(track);
    track.input.addEventListener("input", () => refresh(track));
    track.button.addEventListener("click", event => {
      if (track.input.hidden) {
        for (const item of tracks) {
          item.input.hidden = item !== track;
          refresh(item);
        }
        if (!event.detail) track.input.focus();
      } else {
        track.input.value = track.input.valueAsNumber ? 0 : track.level;
        refresh(track);
      }
    });
  }

  // Two quiet, looping samples generated on demand. No audio files or microphone.
  const play = audio.querySelector(".play");
  const status = audio.querySelector(".hint");
  let context;
  function sample(name) {
    const rate = context.sampleRate;
    const buffer = context.createBuffer(1, rate * 8, rate);
    const data = buffer.getChannelData(0);
    if (name === "Rain") {
      let rain = 0;
      for (let i = 0; i < data.length; i++) {
        rain = .84 * rain + .16 * (Math.random() * 2 - 1);
        data[i] = rain * .35;
      }
    } else {
      const notes = [523.25, 659.25, 783.99, 587.33];
      for (const [index, pitch] of notes.entries()) {
        for (let i = 0; i < rate * 2; i++) {
          const t = i / rate;
          const envelope = Math.min(1, t * 70) * Math.exp(-4 * t);
          data[index * rate * 2 + i] = .12 * envelope * Math.sin(2 * Math.PI * pitch * t);
        }
      }
    }
    return buffer;
  }
  function stop() {
    if (!context) return;
    for (const track of tracks) track.gain = null;
    context.close();
    context = null;
    play.querySelector("span").textContent = "Play samples";
    play.querySelector("path").setAttribute("d", "M6 4l13 8-13 8Z");
    status.textContent = "Samples stopped. Play again at these levels.";
  }
  play.addEventListener("click", async () => {
    if (context) return stop();
    try {
      const current = context = new AudioContext();
      await current.resume();
      if (context !== current) return;
      for (const track of tracks) {
        const source = context.createBufferSource();
        source.buffer = sample(track.name);
        source.loop = true;
        track.gain = context.createGain();
        track.gain.gain.value = track.input.valueAsNumber / 100;
        source.connect(track.gain).connect(context.destination);
        source.start();
      }
      play.querySelector("span").textContent = "Stop samples";
      play.querySelector("path").setAttribute("d", "M5 5h14v14H5Z");
      status.textContent = "Playing samples. Adjust either speaker to mix them.";
    } catch {
      stop();
      status.textContent = "Audio is unavailable. You can still try the sliders.";
    }
  });
  document.addEventListener("visibilitychange", () => { if (document.hidden) stop(); });
  window.addEventListener("pagehide", stop);
  if ("IntersectionObserver" in window) {
    new IntersectionObserver(([entry]) => { if (!entry.isIntersecting) stop(); }).observe(audio);
  }

  enableTopics(document.getElementById("whats-new"), () => {
    if (!base.hidden) showBase();
    if (audio.hidden) stop();
  });

  // Staging omits this chapter until 0.3.2 is available for all desktops.
  const release = document.getElementById("extensions");
  if (!release) return;
  enableTopics(release);
  const post = release.querySelector(".sample-post");
  const comment = document.getElementById("sample-comment");
  const toggle = document.getElementById("comments-toggle");
  toggle.addEventListener("click", () => {
    comment.hidden = !comment.hidden;
    post.classList.toggle("collapsed", comment.hidden);
    post.querySelector(".sample-badge").textContent = comment.hidden ? "Comments hidden" : "Sample article";
    toggle.setAttribute("aria-expanded", !comment.hidden);
    toggle.querySelector("span").textContent = comment.hidden ? "Show comments" : "Hide comments";
  });
  toggle.hidden = false;

  // Mirror the offline example in heion://updates. A seek moves the playhead
  // immediately, but the picture changes only when the missing segment arrives.
  const video = release.querySelector(".sample-video");
  const seek = document.getElementById("seek");
  const steps = [
    ["Waiting for the next part", "0:35 / 0:45", "Load next part", "M6 4l13 8-13 8Z"],
    ["Playing · Stream extended", "0:36 / 1:00", "Try again", "M4 10A8.3 8.3 0 1 1 4 15M4 4v6h6"],
    ["Playing", "0:08 / 0:45", "Seek to 0:35", "M5 5l11 7-11 7ZM19 5v14"],
  ];
  let step = 0;
  seek.addEventListener("click", () => {
    const [status, clock, label, icon] = steps[step];
    video.classList.toggle("waiting", step === 0);
    video.classList.toggle("extended", step === 1);
    video.querySelector("[role=status] span").textContent = status;
    video.querySelector(".video-clock").textContent = clock;
    seek.querySelector("span").textContent = label;
    seek.querySelector("path").setAttribute("d", icon);
    step = (step + 1) % steps.length;
  });
  seek.hidden = false;

  const focus = document.getElementById("focus");
  const historyShot = focus.querySelector(".zoom");
  const historyDay = historyShot.getAttribute("href");
  function paintHistory() {
    const night = document.documentElement.dataset.theme === "dark";
    historyShot.querySelector("img").src = historyShot.href =
      night ? historyDay.replace("-day.webp", "-night.webp") : historyDay;
  }
  function followHistory() {
    if (location.hash === "#focus") focus.open = true;
  }
  paintHistory();
  followHistory();
  window.addEventListener("hashchange", followHistory);
  document.addEventListener("heion-theme", paintHistory);
})();
