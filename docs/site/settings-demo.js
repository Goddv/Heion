// A local, in-memory sample of Settings. The controls only change this section.
(() => {
  const root = document.getElementById("motion");
  if (!root) return;
  const get = selector => root.querySelector(selector);
  const demo = get(".sm-demo");
  const list = get("#sm-list");
  const picker = get("#sm-picker");
  const panels = get("#sm-panels");
  const search = get("#sm-find");
  const results = get("#sm-results");
  const back = get("#sm-back");
  const play = get("#sm-play");
  const slow = get("#sm-slow");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const narrow = matchMedia("(max-width: 46rem)");

  const icon = key => `<svg aria-hidden="true" viewBox="0 0 256 256"><path d="${glyphs[key]}"/></svg>`;
  const choice = (title, items, selected, id = "") =>
    `<label class="sm-row">${title}<select ${id ? `id="${id}"` : ""}>
      ${items.map(value => `<option ${value === selected ? "selected" : ""}>${value}</option>`).join("")}
    </select></label>`;
  const toggle = (title, on = false) =>
    `<label class="sm-row">${title}<span class="sm-switch"><input type="checkbox" ${on ? "checked" : ""}><span></span></span></label>`;
  const sample = (title, value, action) =>
    `<div class="sm-row"><span>${title}<small>${value}</small></span>
       <button type="button" class="sm-forget" data-action="${action}">${action}</button></div>`;
  const colours = {
    Teal: ["#147c7c", "#70ccca"], Mint: ["#1c8a52", "#7ad6a0"],
    Sky: ["#267abe", "#7dc4f0"], Lavender: ["#7254dc", "#a78bfa"],
    Rose: ["#bc3e60", "#f094aa"], Coral: ["#c44a2e", "#f49880"],
    Amber: ["#b26c18", "#f0bb78"], Graphite: ["#545c68", "#acb2bc"],
  };
  const swatches = Object.entries(colours).map(([name, [light, dark]], i) =>
    `<label title="${name}" style="--sm-dot:light-dark(${light},${dark})">
       <input type="radio" name="sm-accent" value="${name}" aria-label="${name}" ${i ? "" : "checked"}>
       <span></span></label>`).join("");
  const themes = ["Auto", "Light", "Dark"].map((name, i) =>
    `<label><input type="radio" name="sm-theme" value="${name}" ${i ? "" : "checked"}>
       <span class="sm-thumb"></span>${name}</label>`).join("");

  // Category order, task names and common searches follow settings_page/search.rs.
  const categories = {
    profiles: ["Profiles", "Choose a profile for this preview.", [
      ["Profiles", "switch user personal work", choice("Active profile", ["Personal", "Work"], "Personal", "sm-profile")],
    ]],
    general: ["General", "Search and downloads.", [
      ["Search engine", "provider google", choice("Search engine", ["Google", "DuckDuckGo", "Bing"], "Google")],
      ["Saving files", "download folder location prompt", choice("Download folder", ["Downloads", "Desktop", "Documents"], "Downloads") +
        toggle("Save files without asking where")],
    ]],
    newtab: ["Home & New Tab", "Choose your homepage, widgets and backdrop.", [
      ["New tabs", "homepage startup", choice("Open with", ["Heion page", "Homepage"], "Heion page")],
      ["Backdrop", "wallpaper background picture horizon fjord animate", choice("Backdrop", ["Fjord", "Horizon", "Match window"], "Fjord") +
        toggle("Animate wallpapers", true)],
    ]],
    appearance: ["Appearance", "Theme, accent colour and motion.", [
      ["Theme", "light dark auto", `<div class="sm-themes">${themes}</div>`],
      ["Accent colour", "color space tint", `<div class="sm-swatches">${swatches}</div>`],
      ["Motion", "reduce animations speed", choice("Animation speed", ["Off", "Quick", "Standard", "Relaxed"], "Standard", "sm-speed")],
    ]],
    tabs: ["Tabs & Sidebar", "Sidebar layout and when tabs sleep.", [
      ["Sidebar", "compact density icons previews", toggle("Compact rows") + toggle("Show site icons", true) + toggle("Show tab previews", true)],
      ["Tab Management", "put idle tabs to sleep suspend memory timer", choice("Put tabs to sleep",
        ["Never", "After 15 min", "After 30 min", "After 1 hour", "After 4 hours", "After 12 hours"], "After 30 min")],
    ]],
    privacy: ["Privacy & Data", "Review data stored by sample sites.", [
      ["Sites with stored data", "cookies clear storage", sample("studio.example", "3 cookies", "Remove") + sample("news.example", "2 cookies", "Remove")],
    ]],
    passwords: ["Passwords", "These sample logins stay in the demo.", [
      ["Saved logins", "keychain passwords autofill", sample("studio.example", "alex@example.com", "Forget") +
        sample("notes.example", "sam@example.com", "Forget")],
    ]],
    websites: ["Websites", "Review permissions for a sample site.", [
      ["Site permissions", "camera microphone", sample("Camera", "studio.example · Allowed", "Forget") +
        sample("Microphone", "studio.example · Blocked", "Forget")],
    ]],
    about: ["About & Updates", "Version, updates and engine.", [
      ["Build and engine", "version servo", '<div class="sm-row">Heion 0.3.0<small>Servo 0.9.0</small></div>'],
      ["Update preferences", "check install restart releases", toggle("Check for updates automatically", true) +
        choice("Check frequency", ["Every hour", "Every 6 hours", "Daily", "Weekly"], "Daily")],
    ]],
  };

  function build() {
    get(".sm-search").insertAdjacentHTML("afterbegin", icon("search"));
    for (const [id, [title, description, tasks]] of Object.entries(categories)) {
      const label = id === "profiles" ? 'Profiles<small id="sm-name">Personal</small>' : title;
      const symbol = id === "profiles" ? '<span id="sm-avatar">P</span>' : icon(id);
      list.insertAdjacentHTML("beforeend", `<button type="button" value="${id}" aria-controls="sm-${id}">
        <span class="sm-icon">${symbol}</span><span>${label}</span></button>`);
      panels.insertAdjacentHTML("beforeend", `<div id="sm-${id}" hidden>
        <div class="sm-heading"><span class="sm-icon">${icon(id)}</span><div><h3>${title}</h3><p>${description}</p></div></div>
        ${tasks.map(([name, , controls]) =>
          `<fieldset class="sm-group"><legend>${name}</legend><div class="sm-card">${controls}</div></fieldset>`).join("")}
      </div>`);
    }
  }

  // Match Slide::at in src/ui/settings_page/rail.rs. Retarget from the last
  // painted position, including the beam's small lead on direction changes.
  const plate = get(".sm-plate");
  const speeds = { Off: 0, Quick: 80, Standard: 140, Relaxed: 250 };
  let position, frame, arrival;
  function duration() {
    return reduced.matches ? 0 : speeds[get("#sm-speed").value] * 1.5 * (slow.checked ? 4 : 1);
  }
  function move(button, ms) {
    cancelAnimationFrame(frame);
    const row = button.getBoundingClientRect();
    if (!row.height) return;
    const target = { y: row.top - list.getBoundingClientRect().top, h: row.height, lead: 0 };
    const start = position || target;
    const distance = target.y - start.y + (target.h - start.h) / 2;
    const limit = value => Math.max(-3, Math.min(3, value));
    const began = performance.now();
    function draw(now) {
      const t = ms ? Math.min(1, Math.max(0, (now - began) / ms)) : 1;
      const blend = t * t * (3 - 2 * t);
      const y = start.y + (target.y - start.y) * blend;
      const h = start.h + (target.h - start.h) * blend;
      const lead = limit(start.lead * (1 - blend) + limit(distance * .065) * 4 * t * (1 - t));
      position = { y, h, lead };
      button.classList.toggle("sm-arrived", Math.abs(target.y - y) < h * .65);
      plate.style.transform = `translateY(${y}px)`;
      plate.style.height = `${h}px`;
      plate.style.setProperty("--sm-lead", lead + "px");
      plate.style.setProperty("--sm-beam", (16 + Math.abs(lead)) + "px");
      if (t < 1) frame = requestAnimationFrame(draw);
    }
    draw(began);
  }

  let active = "appearance";
  let savedQuery = "";
  let timer;
  function select(id, instant = false) {
    active = id;
    search.value = "";
    showResults();
    picker.textContent = categories[id][0];
    arrival?.cancel();
    for (const button of buttons) {
      const on = button.value === id;
      button.setAttribute("aria-pressed", on);
      const panel = get("#sm-" + button.value);
      panel.hidden = !on;
      if (!on) button.classList.remove("sm-arrived");
      if (on) {
        const ms = instant ? 0 : duration();
        move(button, ms);
        if (ms && panel.animate) {
          arrival = panel.animate([{ opacity: .35, transform: "translateY(10px)" }, { opacity: 1, transform: "none" }],
            { duration: ms * 1.3 / 1.5, easing: "ease-out" });
        }
      }
    }
  }
  function settle() {
    move(pressed(active), 0);
  }
  function expand(open) {
    picker.setAttribute("aria-expanded", open);
    if (open) settle();
  }

  let match = 0;
  function highlight(index) {
    const options = [...results.children];
    if (!options.length) return;
    match = (index + options.length) % options.length;
    options.forEach((option, i) => option.setAttribute("aria-selected", i === match));
    const option = options[match];
    search.setAttribute("aria-activedescendant", option.id);
    const bottom = option.offsetTop + option.offsetHeight;
    if (bottom > results.scrollTop + results.clientHeight) results.scrollTop = bottom - results.clientHeight;
    if (option.offsetTop < results.scrollTop) results.scrollTop = option.offsetTop;
  }
  function showResults() {
    const query = search.value.trim().toLowerCase();
    get("#sm-search-page").hidden = !query;
    panels.hidden = Boolean(query);
    back.hidden = Boolean(query) || !savedQuery;
    list.classList.toggle("sm-searching", Boolean(query));
    search.setAttribute("aria-expanded", Boolean(query));
    search.removeAttribute("aria-activedescendant");
    results.replaceChildren();
    match = 0;
    if (!query) return;
    for (const [id, [title, , tasks]] of Object.entries(categories)) {
      tasks.forEach(([name, aliases], index) => {
        const words = [name, title, aliases].join(" ").toLowerCase();
        if (!query.split(/\s+/).every(word => words.includes(word))) return;
        results.insertAdjacentHTML("beforeend", `<button type="button" role="option" tabindex="-1"
          id="sm-option-${id}-${index}" value="${id}" data-task="${index}">${icon(id)}
          <span>${name}<small>${title}</small></span></button>`);
      });
    }
    get("#sm-empty").hidden = Boolean(results.children.length);
    highlight(0);
  }
  function openMatch(option) {
    if (!option) return;
    savedQuery = search.value;
    select(option.value);
    const group = get("#sm-" + active).querySelectorAll(".sm-group")[option.dataset.task];
    const control = group.querySelector("input:checked") || group.querySelector("select, button, input") || group;
    if (control === group) group.tabIndex = -1;
    control.focus();
  }

  function tourLabel(running) {
    play.innerHTML = running ? icon("stop") + "Stop tour" : icon("play") + "Play tour";
  }
  function stop(collapse = true) {
    if (!timer) return;
    clearTimeout(timer);
    timer = null;
    tourLabel(false);
    if (collapse) expand(false);
  }
  function start() {
    savedQuery = "";
    expand(narrow.matches);
    const steps = ["newtab", "tabs", "websites", "appearance"];
    tourLabel(true);
    function step() {
      if (!steps.length) return stop();
      select(steps.shift());
      timer = setTimeout(step, Math.max(980, duration() + 580));
    }
    step();
  }

  // Phosphor glyphs from assets/fonts/Phosphor.ttf. See the licence below.
  const glyphs = {
    "about": "M128 24Q106.5 24 87.5 32.3 68.5 40.3 54.4 54.4 40.3 68.5 32.3 87.5 24 106.5 24 128 24 149.5 32.3 168.5 40.3 187.5 54.4 201.6 68.5 215.8 87.5 223.8 106.5 232 128 232 149.5 232 168.5 223.8 187.5 215.8 201.6 201.6 215.8 187.5 223.8 168.5 232 149.5 232 128L232 128Q232 106.5 223.8 87.5 215.5 68.5 201.5 54.5 187.5 40.5 168.5 32.3 149.5 24 128 24ZM128 216Q109.8 216 93.8 209 77.8 202.3 65.8 190.3 53.8 178.3 47 162.3 40 146.3 40 128 40 109.8 47 93.8 53.8 77.8 65.8 65.8 77.8 53.8 93.8 47 109.8 40 128 40 146.3 40 162.3 47 178.3 53.8 190.3 65.8 202.3 77.8 209 93.8 216 109.8 216 128L216 128Q216 146.3 209 162.3 202.3 178.3 190.3 190.3 178.3 202.3 162.3 209 146.3 216 128 216L128 216ZM144 176Q144 179.3 141.6 181.6 139.3 184 136 184L136 184Q129.3 184 124.6 179.4 120 174.8 120 168L120 168 120 128Q116.8 128 114.4 125.6 112 123.3 112 120 112 116.8 114.4 114.4 116.8 112 120 112L120 112Q126.8 112 131.4 116.6 136 121.3 136 128L136 128 136 168Q139.3 168 141.6 170.4 144 172.8 144 176ZM112 84Q112 79 115.5 75.5 119 72 124 72 129 72 132.5 75.5 136 79 136 84 136 89 132.5 92.5 129 96 124 96L124 96Q119 96 115.5 92.5 112 89 112 84Z",
    "appearance": "M200.8 54Q193.8 47 185.5 41.5 177.3 36 168 32.1 158.8 28.3 148.8 26 138.8 24 128 24 128 24 128 24 128 24 128 24L127 24Q105.5 24.3 86.8 32.5 68 40.8 54.1 54.9 40.3 69 32 87.8 24 106.5 24 128 24 128 24 128 24 128 24 128L24 128Q24 144 28.8 158.8 33.8 173.3 42.8 185.5 51.8 197.8 64.5 207.3 77.3 216.5 93.3 222.3 95.8 223 98.5 223.5 101.3 224 104 224 117.3 224 126.6 214.6 136 205.3 136 192L136 192Q136 185.3 140.6 180.6 145.3 176 152 176L152 176 198.3 176Q198.3 176 198.3 176 198.3 176 198.3 176 209.8 176 218.4 169 227 162 229.3 151.3L229.5 151Q230.8 146 231.4 140.1 232 134.3 232 128 232 127.8 232 127.5 232 127.3 232 127L232 127Q232 116.3 229.8 106.3 227.5 96 223.5 86.8 219.5 77.5 213.8 69.3 208 61 200.8 54L200.8 54ZM213.8 147.5Q212.5 153 208.3 156.5 204 160 198.3 160 198.3 160 198.3 160 198.3 160 198.3 160L152 160Q138.8 160 129.4 169.4 120 178.8 120 192L120 192Q120 198.5 115.3 203.3 110.5 208 104 208 102.5 208 101.1 207.8 99.8 207.5 98.5 207L98.8 207Q85 202.3 74.3 194.5 63.5 186.5 55.9 176.3 48.3 166 44 153.8 40 141.5 40 128 40 128 40 128 40 128 40 128 40 110 46.8 94 53.8 78 65.5 66.1 77.3 54.3 93 47.3 109 40.3 127 40L127 40 128 40Q146 40 162 47 178 53.8 189.9 65.6 201.8 77.5 208.8 93.3 215.8 109.3 216 127.3L216 127.3Q216 127.5 216 127.6 216 127.8 216 128 216 133.3 215.4 138.3 214.8 143.3 213.8 148.3L213.8 147.5ZM140 76Q140 81 136.5 84.5 133 88 128 88 123 88 119.5 84.5 116 81 116 76 116 71 119.5 67.5 123 64 128 64L128 64Q133 64 136.5 67.5 140 71 140 76ZM96 100Q96 105 92.5 108.5 89 112 84 112 79 112 75.5 108.5 72 105 72 100 72 95 75.5 91.5 79 88 84 88L84 88Q89 88 92.5 91.5 96 95 96 100ZM96 156Q96 161 92.5 164.5 89 168 84 168 79 168 75.5 164.5 72 161 72 156 72 151 75.5 147.5 79 144 84 144L84 144Q89 144 92.5 147.5 96 151 96 156ZM184 100Q184 105 180.5 108.5 177 112 172 112 167 112 163.5 108.5 160 105 160 100 160 95 163.5 91.5 167 88 172 88L172 88Q177 88 180.5 91.5 184 95 184 100Z",
    "general": "M128 80Q108 80 94 94 80 108 80 128 80 148 94 162 108 176 128 176 148 176 162 162 176 148 176 128L176 128Q176 108.3 161.9 94.1 147.8 80 128 80L128 80ZM128 160Q114.8 160 105.4 150.6 96 141.3 96 128 96 114.8 105.4 105.4 114.8 96 128 96 141.3 96 150.6 105.4 160 114.8 160 128L160 128Q160 141.3 150.6 150.6 141.3 160 128 160ZM238 107.3Q237.5 105.5 236.5 104.1 235.5 102.8 234 101.8L234 101.8 204.3 84.8 204 51.3Q204 49.3 203.3 47.8 202.5 46.3 201.3 45L201.3 45Q193.5 38.5 184.4 33.3 175.3 28 165.3 24.8L164.5 24.5Q164 24.3 163.4 24.1 162.8 24 162 24 161 24 160 24.3 159 24.5 158 25L158 25 128 41.8 98 25Q97 24.5 96 24.3 95 24 94 24 93.3 24 92.6 24.1 92 24.3 91.3 24.5L91.5 24.5Q80.8 28 71.6 33.3 62.5 38.5 54.5 45.3L54.8 45.3Q53.5 46.3 52.8 47.9 52 49.5 52 51.3L52 51.3 51.8 84.8 22 101.8Q20.5 102.8 19.5 104.1 18.5 105.5 18 107.3L18 107.3Q17 112 16.5 117.3 16 122.5 16 128 16 133.5 16.5 138.9 17 144.3 18.3 149.5L18 148.8Q18.5 150.5 19.5 151.9 20.5 153.3 22 154.3L22 154.3 51.8 171.3 51.8 204.8Q52 206.8 52.8 208.3 53.5 209.8 54.8 211L54.8 211Q62.5 217.5 71.5 222.8 80.5 228 90.8 231.3L91.5 231.5Q92 231.8 92.6 231.9 93.3 232 94 232 95 232 96 231.8 97 231.5 98 231L98 231 128 214.3 158 231Q159 231.5 160 231.8 161 232 162 232 162 232 162 232 162 232 162 232L162 232Q162.8 232 163.4 231.9 164 231.8 164.8 231.5L164.5 231.5Q175.3 228 184.4 222.8 193.5 217.5 201.5 210.8L201.3 210.8Q202.5 209.8 203.3 208.1 204 206.5 204 204.8L204 204.8 204.3 171.3 234 154.3Q235.5 153.3 236.5 151.9 237.5 150.5 238 148.8L238 148.8Q239 144 239.5 138.8 240 133.5 240 128 240 122.5 239.5 117.1 239 111.8 237.8 106.5L238 107.3ZM223 142L194.3 158.3Q193.5 159 192.8 159.8 192 160.5 191.5 161.3L191.3 161.3Q191 162 190.5 162.9 190 163.8 189.5 164.5 189 165.3 188.6 166.4 188.3 167.5 188.3 168.8L188.3 168.8 188.3 201Q182.8 205.3 176.5 208.8 170.3 212.3 163.5 215L162.8 215.3 134 199.3Q133.3 198.8 132.3 198.5 131.3 198.3 130.3 198.3 130 198.3 130 198.3 130 198.3 130 198.3L130 198.3Q129 198.3 128.1 198.3 127.3 198.3 126.3 198.3 126.3 198.3 126.1 198.3 126 198.3 126 198.3 125 198.3 124 198.5 123 198.8 122 199.3L122.3 199.3 93.3 215.3Q86 212.5 79.6 208.9 73.3 205.3 67.8 200.8L68 201 67.8 168.8Q67.8 167.8 67.4 166.6 67 165.5 66.5 164.5L66.5 164.5Q66 163.8 65.6 163 65.3 162.3 64.8 161.5 64.3 160.5 63.5 159.8 62.8 159 61.8 158.5L61.8 158.5 33.3 142.3Q32.5 139 32.3 135.4 32 131.8 32 128 32 124.3 32.4 120.6 32.8 117 33.3 113.5L33.3 114 61.8 97.8Q62.5 97 63.3 96.3 64 95.5 64.8 94.8L64.8 94.8Q65 94 65.5 93.1 66 92.3 66.5 91.5 67 90.8 67.4 89.6 67.8 88.5 67.8 87.3L67.8 87.3 67.8 55Q73.3 50.8 79.5 47.3 85.8 43.8 92.5 41L93.3 40.8 122 56.8Q122.8 57.3 123.8 57.5 124.8 57.8 126 57.8 126 57.8 126 57.8 126 57.8 126 57.8L126 57.8Q127 57.8 127.9 57.8 128.8 57.8 129.8 57.8 129.8 57.8 129.9 57.8 130 57.8 130 57.8 131 57.8 132 57.5 133 57.3 134 56.8L133.8 56.8 162.8 40.8Q170 43.5 176.4 47.1 182.8 50.8 188.3 55.3L188 55 188.3 87.3Q188.3 88.3 188.6 89.4 189 90.5 189.5 91.5L189.5 91.5Q190 92.3 190.4 93 190.8 93.8 191.3 94.5 191.8 95.5 192.5 96.3 193.3 97 194.3 97.5L194.3 97.5 222.8 113.8Q223.5 117 223.8 120.6 224 124.3 224 128.3 224 131.8 223.8 135.4 223.5 139 222.8 142.8L223 142Z",
    "newtab": "M219.3 108.8L139.3 28.8Q137.3 26.5 134.3 25.3 131.3 24 128 24 124.8 24 121.8 25.3 118.8 26.5 116.8 28.8L36.8 108.8Q34.5 110.8 33.3 113.8 32 116.8 32 120 32 120 32 120 32 120 32 120L32 120 32 216Q32 219.3 34.4 221.6 36.8 224 40 224L40 224 104 224Q107.3 224 109.6 221.6 112 219.3 112 216L112 216 112 160 144 160 144 216Q144 219.3 146.4 221.6 148.8 224 152 224L152 224 216 224Q219.3 224 221.6 221.6 224 219.3 224 216L224 216 224 120Q224 120 224 120 224 120 224 120 224 116.8 222.8 113.8 221.5 110.8 219.3 108.8L219.3 108.8ZM208 208L160 208 160 152Q160 148.8 157.6 146.4 155.3 144 152 144L152 144 104 144Q100.8 144 98.4 146.4 96 148.8 96 152L96 152 96 208 48 208 48 120 128 40 208 120Z",
    "passwords": "M208 80L176 80 176 56Q176 36 162 22 148 8 128 8 108 8 94 22 80 36 80 56L80 56 80 80 48 80Q41.3 80 36.6 84.6 32 89.3 32 96L32 96 32 208Q32 214.8 36.6 219.4 41.3 224 48 224L48 224 208 224Q214.8 224 219.4 219.4 224 214.8 224 208L224 208 224 96Q224 89.3 219.4 84.6 214.8 80 208 80ZM96 56Q96 42.8 105.4 33.4 114.8 24 128 24 141.3 24 150.6 33.4 160 42.8 160 56L160 56 160 80 96 80ZM208 208L48 208 48 96 208 96Z",
    "play": "M232.5 114.5L88.3 26.3Q86.5 25.3 84.4 24.6 82.3 24 80 24 77.8 24 75.8 24.5 73.8 25 72 26L72 26Q68.5 28 66.3 31.8 64 35.5 64 39.8L64 216.3Q64 222.8 68.6 227.4 73.3 232 80 232 80 232 80 232 80 232 80 232L80 232Q82.3 232 84.4 231.4 86.5 230.8 88.5 229.5L88.3 229.8 232.5 141.5Q235.8 139.5 237.9 135.9 240 132.3 240 128 240 123.8 237.9 120.3 235.8 116.8 232.5 114.5L232.5 114.5ZM80 216L80 40 223.8 128Z",
    "privacy": "M208 40L48 40Q41.3 40 36.6 44.6 32 49.3 32 56L32 56 32 112Q32 131.8 36.3 147.8 40.8 163.8 47.5 176.3 54.3 188.8 62.5 198.3 71 207.5 79 214.3 96.3 228.3 110.8 233.9 125.3 239.5 126 239.8 126.5 239.8 127 239.9 127.5 240 128 240 128.5 240 129.1 239.9 129.8 239.8 130.3 239.8L130.3 239.8Q131 239.5 145.4 233.9 159.8 228.3 177.3 214.3 185.3 207.5 193.5 198.3 201.8 188.8 208.5 176.3 215.3 163.8 219.8 147.8 224 131.8 224 112L224 56Q224 49.3 219.4 44.6 214.8 40 208 40L208 40ZM208 112Q208 126 205.5 138.5 203 151 197.9 162.3 192.8 173.5 185 183.3 177.5 193 167.5 201.5 159 208.5 149.3 214 139.5 219.5 129 223.3L128 223.5Q116.8 219.8 107 214.1 97.3 208.5 88.8 201.8L89 201.8Q78.8 193.5 71.3 183.5 63.5 173.8 58.4 162.5 53.3 151.3 50.5 138.8 48 126 48 112L48 56 208 56ZM82.3 141.8Q81.3 140.5 80.6 139.1 80 137.8 80 136 80 132.8 82.4 130.4 84.8 128 88 128 89.8 128 91.1 128.6 92.5 129.3 93.8 130.3L112 148.8 162.3 98.3Q163.5 97.3 164.9 96.6 166.3 96 168 96 171.3 96 173.6 98.4 176 100.8 176 104 176 105.8 175.4 107.1 174.8 108.5 173.8 109.8L117.8 165.8Q116.5 166.8 115.1 167.4 113.8 168 112 168 110.3 168 108.9 167.4 107.5 166.8 106.3 165.8L106.3 165.8Z",
    "profiles": "M128 24Q106.5 24 87.5 32.3 68.5 40.3 54.4 54.4 40.3 68.5 32.3 87.5 24 106.5 24 128 24 149.5 32.3 168.5 40.3 187.5 54.4 201.6 68.5 215.8 87.5 223.8 106.5 232 128 232 149.5 232 168.5 223.8 187.5 215.8 201.6 201.6 215.8 187.5 223.8 168.5 232 149.5 232 128L232 128Q232 106.5 223.8 87.5 215.5 68.5 201.5 54.5 187.5 40.5 168.5 32.3 149.5 24 128 24ZM74 197.5Q82.8 184 96.9 176 111 168 128 168 145 168 159.1 176 173.3 184 181.8 197.3L182 197.5Q171 206.3 157.1 211.1 143.3 216 128 216 112.8 216 98.9 211 85 206 74 197.3L74 197.5ZM96 120Q96 106.8 105.4 97.4 114.8 88 128 88 141.3 88 150.6 97.4 160 106.8 160 120 160 133.3 150.6 142.6 141.3 152 128 152L128 152Q114.8 152 105.4 142.6 96 133.3 96 120ZM193.8 186.5Q187 176.8 178 169.5 169 162.3 158.3 157.8L157.8 157.8Q166 151 171 141.3 176 131.5 176 120 176 100 162 86 148 72 128 72 108 72 94 86 80 100 80 120 80 131.5 85 141.3 90 151 98.3 157.5L98.3 157.8Q87.3 162.3 78.1 169.5 69 176.8 62.5 186.3L62.3 186.5Q52 174.8 46 159.8 40 144.8 40 128 40 109.8 47 93.8 53.8 77.8 65.8 65.8 77.8 53.8 93.8 46.8 109.8 40 128 40 146.3 40 162.3 46.8 178.3 53.8 190.3 65.8 202.3 77.8 209 93.8 216 109.8 216 128 216 144.8 210 159.8 204 174.8 193.8 186.5L193.8 186.5Z",
    "search": "M229.8 218.3L179.5 168.3Q189 157 194.5 142.5 200 128 200 112 200 93.8 193 77.5 186.3 61.5 174.3 49.6 162.3 37.8 146.3 30.8 130.3 23.8 112 23.8 93.8 23.8 77.5 30.8 61.5 37.8 49.6 49.6 37.8 61.5 30.8 77.5 23.8 93.8 23.8 112 23.8 130.3 30.8 146.3 37.8 162.3 49.6 174.3 61.5 186.3 77.5 193 93.8 200 112 200 128 200 142.5 194.5 157 189 168.5 179.5L168.3 179.5 218.3 229.8Q219.5 230.8 220.9 231.4 222.3 232 224 232 227.3 232 229.6 229.6 232 227.3 232 224 232 222.3 231.4 220.9 230.8 219.5 229.8 218.3L229.8 218.3ZM40 112Q40 97 45.8 84 51.3 70.8 61 61 70.8 51.3 84 45.8 97 40 112 40 127 40 140 45.8 153.3 51.3 163 61 172.8 70.8 178.3 84 184 97 184 112 184 127 178.3 140 172.8 153.3 163 163 153.3 172.8 140 178.3 127 184 112 184L112 184Q97 184 84 178.3 71 172.8 61.1 162.9 51.3 153 45.8 140 40 127 40 112Z",
    "stop": "M205.8 194.3Q206.8 195.5 207.4 196.9 208 198.3 208 200 208 203.3 205.6 205.6 203.3 208 200 208 198.3 208 196.9 207.4 195.5 206.8 194.3 205.8L128 139.3 61.8 205.8Q60.5 206.8 59.1 207.4 57.8 208 56 208 52.8 208 50.4 205.6 48 203.3 48 200 48 198.3 48.6 196.9 49.3 195.5 50.3 194.3L50.3 194.3 116.8 128 50.3 61.8Q49.3 60.5 48.6 59.1 48 57.8 48 56 48 52.8 50.4 50.4 52.8 48 56 48 57.8 48 59.1 48.6 60.5 49.3 61.8 50.3L128 116.8 194.3 50.3Q195.5 49.3 196.9 48.6 198.3 48 200 48 203.3 48 205.6 50.4 208 52.8 208 56 208 57.8 207.4 59.1 206.8 60.5 205.8 61.8L205.8 61.8 139.3 128Z",
    "tabs": "M216 40L40 40Q33.3 40 28.6 44.6 24 49.3 24 56L24 56 24 200Q24 206.8 28.6 211.4 33.3 216 40 216L40 216 216 216Q222.8 216 227.4 211.4 232 206.8 232 200L232 200 232 56Q232 49.3 227.4 44.6 222.8 40 216 40ZM40 56L80 56 80 200 40 200ZM216 200L96 200 96 56 216 56Z",
    "websites": "M128 24L128 24Q106.5 24 87.5 32.3 68.5 40.3 54.4 54.4 40.3 68.5 32.3 87.5 24 106.5 24 128 24 149.5 32.3 168.5 40.3 187.5 54.4 201.6 68.5 215.8 87.5 223.8 106.5 232 128 232 149.5 232 168.5 223.8 187.5 215.8 201.6 201.6 215.8 187.5 223.8 168.5 232 149.5 232 128L232 128Q232 106.5 223.8 87.5 215.5 68.5 201.5 54.5 187.5 40.5 168.5 32.3 149.5 24 128 24L128 24ZM215.5 120L175.8 120Q175 106.3 172.5 94.5 169.8 83 165.8 73.3 161.8 63.5 157.3 55.8 152.8 48.3 148.5 42.5 162 45.8 173.8 53 185.5 60.3 194.4 70.4 203.3 80.5 208.8 93 214.3 105.5 215.5 119.8L215.8 120ZM96.3 136L159.8 136Q159 151.5 155.3 164.3 151.5 176.8 146.6 186.4 141.8 196 136.8 202.8 131.5 209.3 128 213 124.5 209.3 119.3 202.8 114.3 196 109.4 186.4 104.5 176.8 100.8 164.3 97 151.5 96.3 136ZM96.3 120Q97 104.5 100.8 91.8 104.5 79.3 109.4 69.6 114.3 60 119.3 53.3 124.5 46.8 128 43 131.5 46.8 136.8 53.3 141.8 60 146.6 69.6 151.5 79.3 155.3 91.8 159 104.5 159.8 120ZM107.5 42.5Q103.3 48.3 98.8 55.8 94.3 63.5 90.3 73.3 86.3 83 83.5 94.5 81 106.3 80.3 120L40.3 120Q41.8 105.8 47.3 93.3 52.8 80.5 61.6 70.4 70.5 60.3 82 53 93.5 45.8 107 42.5L107.5 42.5ZM40.3 136L80.3 136Q81 149.8 83.8 161.5 86.5 173 90.4 182.8 94.3 192.5 98.8 200.3 103.3 207.8 107.5 213.5 94 210.3 82.3 203 70.5 195.8 61.6 185.6 52.8 175.5 47.3 163 41.8 150.5 40.5 136.3L40.3 136ZM148.3 213.5Q152.8 207.8 157.3 200.3 161.8 192.5 165.6 182.8 169.5 173 172.3 161.5 175 149.8 175.8 136L215.5 136Q214.3 150.3 208.8 162.8 203.3 175.5 194.4 185.6 185.5 195.8 174 203 162.5 210.3 149 213.5L148.5 213.5Z"
};
  build();
  const buttons = [...list.querySelectorAll("button")];
  const speed = get("#sm-speed");
  const pressed = id => buttons.find(button => button.value === id);
  list.addEventListener("click", event => {
    const button = event.target.closest("button");
    if (!button) return;
    savedQuery = "";
    select(button.value);
    if (narrow.matches) {
      expand(false);
      picker.focus();
    }
  });
  list.addEventListener("keydown", event => {
    if (event.key === "Escape" && narrow.matches) {
      expand(false);
      picker.focus();
      return;
    }
    const index = buttons.indexOf(event.target);
    if (index < 0) return;
    const next = { ArrowUp: index - 1, ArrowDown: index + 1, Home: 0, End: buttons.length - 1 }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    const button = buttons[(next + buttons.length) % buttons.length];
    savedQuery = "";
    button.focus();
    select(button.value);
  });
  picker.addEventListener("click", () => {
    const opening = picker.getAttribute("aria-expanded") !== "true";
    expand(opening);
    if (opening) pressed(active).focus({ preventScroll: true });
  });
  search.addEventListener("input", () => {
    savedQuery = "";
    expand(false);
    showResults();
  });
  search.addEventListener("keydown", event => {
    if (event.key === "Escape") {
      search.value = "";
      showResults();
    } else if (event.key === "Enter") {
      event.preventDefault();
      openMatch(results.children[match]);
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      highlight(match + (event.key === "ArrowDown" ? 1 : -1));
    }
  });
  results.addEventListener("click", event => openMatch(event.target.closest("button")));
  back.addEventListener("click", () => {
    search.value = savedQuery;
    showResults();
    search.focus();
  });
  panels.addEventListener("click", event => {
    const button = event.target.closest(".sm-forget");
    if (!button) return;
    const removed = button.parentElement.classList.toggle("sm-removed");
    button.textContent = removed ? "Undo" : button.dataset.action;
  });
  panels.addEventListener("change", ({ target }) => {
    if (target.name === "sm-theme") {
      demo.style.colorScheme = target.value === "Auto" ? "" : target.value.toLowerCase();
    } else if (target.name === "sm-accent") {
      const [light, dark] = colours[target.value];
      demo.style.setProperty("--sm-key", `light-dark(${light},${dark})`);
    } else if (target.id === "sm-profile") {
      get("#sm-name").textContent = target.value;
      get("#sm-avatar").textContent = target.value[0];
    } else if (target === speed) {
      updateMotion();
    }
  });
  function updateMotion() {
    if (!duration()) arrival?.cancel();
    slow.disabled = !duration();
    speed.disabled = reduced.matches;
    settle();
  }

  demo.hidden = get(".sm-controls").hidden = false;
  tourLabel(false);
  select(active, true);
  updateMotion();
  reduced.addEventListener("change", updateMotion);
  play.addEventListener("click", () => timer ? stop() : start());
  demo.addEventListener("pointerdown", () => stop(false));
  demo.addEventListener("focusin", () => stop(false));
  document.addEventListener("visibilitychange", () => { if (document.hidden) stop(); });
  if (typeof ResizeObserver !== "undefined") new ResizeObserver(settle).observe(list);
})();

/*
MIT License

Copyright (c) 2020-2021 Phosphor Icons

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/
