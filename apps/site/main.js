/* Merlin website. Plain JS, no dependencies. */
(() => {
  "use strict";

  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => Array.from(r.querySelectorAll(s));
  const el = (tag, attrs = {}, html) => {
    const n = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs)) {
      if (k === "class") n.className = v;
      else if (k === "style") n.style.cssText = v;
      else if (k.startsWith("on")) n.addEventListener(k.slice(2), v);
      else n.setAttribute(k, v);
    }
    if (html != null) n.innerHTML = html;
    return n;
  };
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const fmt = (n, dec) => Number(n).toLocaleString("en-US", { minimumFractionDigits: dec ?? 0, maximumFractionDigits: dec ?? 2 });
  const REPO = "kylianmarceau/merlin";
  const themeParam = new URLSearchParams(location.search).get("theme");
  if (themeParam === "light" || themeParam === "dark") document.documentElement.dataset.theme = themeParam;

  /* ---------------- Nav ---------------- */
  const nav = $("#nav");
  const heroEl = $(".hero");
  const onScroll = () => nav.classList.toggle("solid", scrollY > heroEl.offsetHeight - 72);
  addEventListener("scroll", onScroll, { passive: true });
  onScroll();

  /* ---------------- Reveal ---------------- */
  const io = new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      e.target.classList.add("in");
      e.target.dispatchEvent(new CustomEvent("reveal"));
      io.unobserve(e.target);
    }
  }, { rootMargin: "0px 0px -8% 0px", threshold: 0.12 });
  $$(".reveal, [data-anim], .stroke").forEach((n) => io.observe(n));

  /* ---------------- Hero scenes ---------------- */
  const SCENES = [
    ["alpine", "Alpine"], ["aurora", "Aurora"], ["lighthouse", "Lighthouse"],
    ["dunes", "Dunes"], ["moor", "Moor"], ["tundra", "Tundra"],
  ];
  const sceneRow = $("#scenes");
  const sceneName = $("#sceneName");
  const vids = [$("#vA"), $("#vB")];
  let front = 0, sceneIdx = 0, holdTimer = 0, heroVisible = true;
  const sceneBtns = SCENES.map(([id, name], i) => {
    const b = el("button", { class: "scene", type: "button", "aria-label": `Show the ${name} scene`, "aria-pressed": i === 0 ? "true" : "false" },
      `<img src="assets/scenes/${id}.jpg" alt="" loading="lazy"><svg class="ring" viewBox="0 0 60 60" aria-hidden="true"><circle cx="30" cy="30" r="28" pathLength="1"/></svg>`);
    b.addEventListener("click", () => showScene(i, true));
    sceneRow.append(b);
    return b;
  });
  function setProgress(p) {
    const c = sceneBtns[sceneIdx].querySelector("circle");
    c.style.setProperty("--p", String(1 - Math.max(0, Math.min(1, p))));
  }
  function showScene(i, user) {
    clearTimeout(holdTimer);
    sceneBtns.forEach((b, j) => { b.setAttribute("aria-pressed", j === i ? "true" : "false"); b.querySelector("circle").style.setProperty("--p", "1"); });
    sceneIdx = i;
    sceneName.textContent = SCENES[i][1];
    const [id] = SCENES[i];
    if (reduced) { $("#heroPoster").src = `assets/scenes/${id}.jpg`; vids.forEach((v) => v.classList.add("off")); return; }
    const next = user || vids[front].src ? vids[1 - front] : vids[front];
    const cur = vids[front];
    next.poster = `assets/scenes/${id}.jpg`;
    next.preload = "auto";
    next.src = `assets/scenes/${id}.mp4`;
    next.currentTime = 0;
    const go = () => {
      next.play().catch(() => {});
      if (next !== cur) { next.classList.remove("off"); cur.classList.add("off"); setTimeout(() => cur.pause(), 1400); front = vids.indexOf(next); }
    };
    if (next.readyState >= 3) go(); else next.addEventListener("canplay", go, { once: true });
  }
  vids.forEach((v) => {
    v.addEventListener("timeupdate", () => { if (v === vids[front] && v.duration) setProgress(v.currentTime / v.duration); });
    v.addEventListener("ended", () => {
      if (v !== vids[front]) return;
      setProgress(1);
      holdTimer = setTimeout(() => { if (heroVisible) showScene((sceneIdx + 1) % SCENES.length); }, 4200);
    });
  });
  new IntersectionObserver(([e]) => {
    heroVisible = e.isIntersecting;
    const v = vids[front];
    if (!v.src) return;
    if (heroVisible && v.paused && !v.ended) v.play().catch(() => {});
    else if (!heroVisible) v.pause();
    if (heroVisible && v.ended) showScene((sceneIdx + 1) % SCENES.length);
  }).observe($(".hero"));
  if (!reduced) { vids[0].src = "assets/scenes/alpine.mp4"; vids[0].play().catch(() => {}); }

  /* Painted edge under the hero */
  (function paintEdge() {
    const hero = $(".hero");
    let d = "M0,44 L0,26";
    let seed = 7;
    const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
    for (let x = 0; x <= 1440; x += 18) d += ` Q${x + 9},${18 + rnd() * 16} ${x + 18},${20 + rnd() * 14}`;
    d += " L1440,44 Z";
    hero.append(el("div", { class: "edge bottom", "aria-hidden": "true" },
      `<svg viewBox="0 0 1440 44" preserveAspectRatio="none"><path d="${d}" fill="var(--paper)"/></svg>`));
  })();

  /* ---------------- Copy buttons ---------------- */
  $$("[data-copy]").forEach((b) => b.addEventListener("click", async () => {
    try { await navigator.clipboard.writeText(b.dataset.copy); } catch { /* no clipboard: still show the command */ }
    b.classList.add("done");
    const use = b.querySelector("use");
    use?.setAttribute("href", "#i-check");
    setTimeout(() => { b.classList.remove("done"); use?.setAttribute("href", "#i-copy"); }, 1800);
  }));

  /* ---------------- Latest release ---------------- */
  fetch(`https://api.github.com/repos/${REPO}/releases/latest`, { headers: { Accept: "application/vnd.github+json" } })
    .then((r) => (r.ok ? r.json() : Promise.reject()))
    .then((rel) => {
      const ver = String(rel.tag_name || "").replace(/^v/, "");
      if (ver) $("#relVer").textContent = ver;
      const dmg = (rel.assets || []).find((a) => /arm64\.dmg$/.test(a.name));
      if (dmg) {
        $$("[data-dmg]").forEach((a) => { if (a.closest(".way")) a.href = dmg.browser_download_url; });
        const lbl = $("[data-dmg-label]");
        if (lbl) lbl.textContent = `Download ${ver}`;
      }
      const firstLine = String(rel.name || "").replace(/^Merlin\s*[\d.]+\s*[:·—-]?\s*/i, "").trim();
      if (firstLine && firstLine.length < 60) $("#relPill span").textContent = firstLine;
    })
    .catch(() => {});

  /* ---------------- Keys marquee ---------------- */
  const KEYS1 = [
    [["f"], "Follow a link", 1], [["j"], "Scroll down"], [["g", "g"], "Top of page"], [["⌘", "K"], "Palette", 1], [["J"], "Next tab"],
    [["⌃W", "v"], "Split side by side"], [["/"], "Find in page"], [["y", "y"], "Copy URL"], [["g", "O"], "Page outline"], [["t"], "New tab"],
    [["H"], "Back"], [["g", "e"], "Edit in Neovim", 1],
  ];
  const KEYS2 = [
    [["F"], "Open in new tab"], [["b"], "Switch tab"], [["d"], "Close tab"], [["u"], "Reopen tab"], [["g", "w"], "Spaces", 1],
    [["]", "]"], "Next heading"], [["y", "M"], "Page as Markdown"], [["g", "f"], "Peek at a link"], [["m", "a"], "Set a mark"],
    [["q", "a"], "Record a macro"], [["?"], "Every key", 1], [["⌘", "S"], "Hide the tabs"],
  ];
  const kc = ([keys, label, y]) => `<span class="kc${y ? " y" : ""}"><span class="caps">${keys.map((k) => `<kbd>${esc(k)}</kbd>`).join("")}</span>${esc(label)}</span>`;
  const fillMq = (n, list) => { const h = list.map(kc).join(""); n.innerHTML = h + h; n.lastElementChild && $$(".kc", n).slice(list.length).forEach((x) => x.setAttribute("aria-hidden", "true")); };
  fillMq($("#mq1"), KEYS1);
  fillMq($("#mq2"), KEYS2);

  /* ---------------- Feature card animations ---------------- */
  (function palette() {
    const q = $("#palType"); const list = q.closest(".pal").querySelector("ul");
    const SETS = [
      ["spl", [["Split side by side", "⌃W v"], ["Split stacked", "⌃W s"], ["Close split", "⌃W o"]]],
      ["rust", [["doc.rust-lang.org/book", "tab"], ["Search history for “rust”", "gh"], ["Search the web for “rust”", "↵"]]],
      ["space w", [["Go to space Work", "gw"], ["New space with its own data", ""], ["Save space as…", ""]]],
    ];
    let si = 0;
    const run = async () => {
      const [text, items] = SETS[si++ % SETS.length];
      for (let i = 0; i <= text.length; i++) { q.textContent = text.slice(0, i); await new Promise((r) => setTimeout(r, 110)); }
      list.innerHTML = items.map(([a, k]) => `<li><span>${esc(a)}</span>${k ? `<kbd>${esc(k)}</kbd>` : ""}</li>`).join("");
      setTimeout(run, 2600);
    };
    if (!reduced) setTimeout(run, 1200);
  })();

  (function blockLog() {
    const log = $("#blockLog"); if (!log) return;
    const HOSTS = ["pixel.adnetwork.example/track.gif", "cdn.popunder.example/load.js", "metrics.example-ads.net/collect", "banner.example/300x250.html", "beacon.trackr.example/v2/event", "ads.sponsored.example/slot.js", "fingerprint.example/fp.min.js"];
    let i = 0;
    const add = () => {
      const row = el("div", {}, `<b>✕</b><span>${HOSTS[i++ % HOSTS.length]}</span>`);
      log.append(row);
      while (log.children.length > 6) log.firstElementChild.remove();
    };
    for (let k = 0; k < 4; k++) add();
    if (!reduced) setInterval(() => { if (!document.hidden) add(); }, 1700);
  })();

  /* ---------------- App icons ---------------- */
  (function icons() {
    const NAMES = ["paper", "ink", "butter", "poppy", "blush", "raspberry", "sunshine", "tangerine", "parade", "mint", "cobalt", "lilac", "crocus", "snow", "terracotta", "queen of night", "midnight"];
    const file = (n) => `assets/icons/${n.replaceAll(" ", "-")}.png`;
    const shelf = $("#iconShelf");
    NAMES.forEach((n, i) => {
      const b = el("button", { class: "icon-b", type: "button", style: `--i:${i}`, "aria-pressed": i === 0 ? "true" : "false", "aria-label": `Use the ${n} icon on this page` },
        `<img src="${file(n)}" alt="" width="320" height="320"><span>${n}</span>`);
      b.addEventListener("click", () => {
        $$(".icon-b", shelf).forEach((x) => x.setAttribute("aria-pressed", x === b ? "true" : "false"));
        $$(".brand img").forEach((img) => (img.src = file(n)));
        $("link[rel=icon]").href = file(n);
      });
      shelf.append(b);
    });
  })();

  /* ---------------- Count-up ---------------- */
  $$("[data-count]").forEach((n) => {
    const target = parseFloat(n.dataset.count);
    const dec = n.dataset.dec != null ? +n.dataset.dec : (String(target).split(".")[1] || "").length;
    const run = () => {
      if (reduced) { n.textContent = fmt(target, dec); return; }
      const t0 = performance.now(), dur = 1400;
      const step = (t) => {
        const p = Math.min(1, (t - t0) / dur), e = 1 - Math.pow(1 - p, 4);
        n.textContent = fmt(target * e, dec);
        if (p < 1) requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
    };
    const o = new IntersectionObserver(([e]) => { if (e.isIntersecting) { run(); o.disconnect(); } }, { threshold: 0.4 });
    o.observe(n);
  });

  /* ---------------- Benchmarks ---------------- */
  const BROWSERS = [
    ["Merlin", "#f6d44a"], ["Ardia", "#7f8fd6"], ["Dia", "#b39ddf"], ["Zen", "#5fb3a6"],
  ];
  const BENCH = {
    Memory: [
      ["1 loaded tab", "MiB, lower is better", [225.5, 387.5, 529.1, 748.9]],
      ["10 loaded tabs", "MiB, lower is better", [577.4, 761.2, 1028.4, 829.3]],
      ["20 loaded tabs", "MiB, lower is better", [789.4, 1023.0, 1377.3, 998.2]],
      ["50 loaded tabs", "MiB, lower is better", [1513.0, 1692.7, 2514.9, 1208.4]],
      ["100 loaded tabs", "MiB, lower is better", [2579.4, 2836.4, 4146.6, 1267.7]],
      ["15 s after closing 99 tabs", "MiB, lower is better", [373.5, 404.0, 660.9, 1001.7]],
    ],
    Startup: [
      ["Link from another app to first paint", "ms, cold launch, lower is better", [619, 793, 5005, 1135]],
      ["Restore session to first paint", "ms, lower is better", [539, 651, null, null]],
      ["Relaunch to visible window", "ms, lower is better", [523, 520, 3532, 904]],
      ["New tab to first paint", "ms, median, lower is better", [89.3, 122.7, 135.6, 358.0]],
      ["New window to first paint", "ms, median, lower is better", [122.1, 138.4, 202.1, null]],
      ["Switch tabs with 100 open", "ms, median, lower is better", [13, 13, 30.5, 27.5]],
    ],
    Web: [
      ["Speedometer 3.1", "Web-app responsiveness, higher is better", [46.6, 42.1, 42.5, 37.5], true],
      ["JetStream 3.0", "JavaScript and WebAssembly, higher is better", [318.22, 316.07, 322.57, 206.19], true],
      ["MotionMark 1.3.2", "Graphics, higher is better", [6717.83, 5630.9, 7653.31, 2037.94], true],
    ],
    Power: [
      ["GPU, 11 tabs idle", "Whole-Mac GPU power, W, lower is better", [0.09, 0.45, 0.15, 0.36]],
      ["GPU, scrolling", "Whole-Mac GPU power, W, lower is better", [0.20, 0.69, 0.48, 0.53]],
      ["GPU, 1080p video", "Whole-Mac GPU power, W, lower is better", [0.21, 0.69, 0.51, 0.48]],
      ["GPU, switching tabs", "Whole-Mac GPU power, W, lower is better", [0.13, 0.51, 0.35, 0.37]],
      ["GPU, 100 tabs idle", "Whole-Mac GPU power, W, lower is better", [0.10, 0.45, 0.37, 0.32]],
      ["Browser CPU, 11 tabs in view", "CPU energy, mW, lower is better", [1.5, 160.9, 32.3, 309.5]],
    ],
  };
  const charts = $("#charts"), tabs = $("#benchTabs");
  $("#benchLegend").innerHTML = BROWSERS.map(([n, c]) => `<span><i style="--c:${c}"></i>${n}</span>`).join("");
  function renderBench(name) {
    $$("button", tabs).forEach((b) => b.setAttribute("aria-selected", b.textContent === name ? "true" : "false"));
    charts.classList.remove("go");
    charts.innerHTML = BENCH[name].map(([title, unit, vals, higher]) => {
      const present = vals.filter((v) => v != null);
      const max = Math.max(...present);
      const best = higher ? Math.max(...present) : Math.min(...present);
      const dec = present.some((v) => v < 1) ? 2 : present.some((v) => v % 1) ? 1 : 0;
      return `<div class="chart"><h4>${esc(title)}</h4><div class="unit">${esc(unit)}</div><div class="bars">${
        vals.map((v, i) => {
          const [who, c] = BROWSERS[i];
          if (v == null) return `<div class="bar na"><span class="who">${who}</span><span class="track"><span class="val">not observed</span></span></div>`;
          const w = Math.max(1.5, (v / max) * 82);
          return `<div class="bar${i === 0 ? " me" : ""}" style="--c:${c};--w:${w}%;--i:${i}"><span class="who">${who}</span><span class="track"><span class="fill"></span><span class="val">${fmt(v, dec)}${v === best ? "<em>best</em>" : ""}</span></span></div>`;
        }).join("")
      }</div></div>`;
    }).join("");
    requestAnimationFrame(() => requestAnimationFrame(() => benchSeen && charts.classList.add("go")));
  }
  let benchSeen = false;
  Object.keys(BENCH).forEach((name, i) => {
    const b = el("button", { type: "button", role: "tab", "aria-selected": i === 0 ? "true" : "false" }, name);
    b.addEventListener("click", () => renderBench(name));
    tabs.append(b);
  });
  renderBench("Memory");
  new IntersectionObserver(([e], o) => { if (e.isIntersecting) { benchSeen = true; charts.classList.add("go"); o.disconnect(); } }, { threshold: 0.25 }).observe(charts);

  /* =====================================================================
     Live demo
     ===================================================================== */
  const mwin = $("#mwin");
  const PAGES = {
    newtab: { title: "New Tab", url: "", color: "#6b5bb5", l: "", newtab: true },
    falcon: {
      title: "The merlin · Field notes", url: "birds.wiki/merlin", color: "#aa4c32", l: "F",
      html: `<span class="kicker">Field notes · Birds of open country</span><h1>The merlin</h1>
<p>The merlin is a small falcon of moors, coasts and open forest. It hunts with fast, low flight, often a metre above the ground, and takes small birds in the air after a short chase. It wins by agility rather than size.</p>
<div class="art" style="background-image:url(assets/scenes/moor.jpg)"></div>
<h2>Close relatives</h2>
<p>It is a little smaller than the <a data-go="kestrel">kestrel</a> and far smaller than the peregrine. Unlike the kestrel it seldom hovers, preferring to surprise its prey with a burst of speed.</p>
<h2>Migration</h2>
<p>Birds from the far north travel south in autumn, following the coasts. Read more about their <a data-go="migration">migration routes</a> and how they winter along estuaries.</p>
<h2>Elsewhere</h2>
<p>From today's front page: <a data-go="tidings">Tidings</a>. Unrelated, but someone left the <a data-go="rust">Rust book</a> open.</p>
<p>Like most falcons, the merlin does not build a nest of its own. It lays in the old nest of a crow or on the ground among heather, and the young fly about a month after hatching.</p>
<p>In winter it can be seen hunting over salt marsh and stubble fields, flying low enough that its prey doesn't see it coming until the last moment.</p>`,
    },
    kestrel: {
      title: "The kestrel · Field notes", url: "birds.wiki/kestrel", color: "#c0703e", l: "K",
      html: `<span class="kicker">Field notes · Birds of open country</span><h1>The kestrel</h1>
<p>The kestrel hangs in the wind over verges and fields, tail fanned and head perfectly still, before dropping onto a vole. Where the <a data-go="falcon">merlin</a> chases, the kestrel waits.</p>
<div class="art" style="background-image:url(assets/scenes/dunes.jpg)"></div>
<h2>Where to see one</h2>
<p>Motorway embankments are a good bet. So are the cliffs on the <a data-go="migration">coastal migration routes</a>, where both falcons pass in autumn.</p>`,
    },
    migration: {
      title: "Migration routes · Field notes", url: "birds.wiki/merlin/migration", color: "#3e6fb0", l: "M",
      html: `<span class="kicker">Field notes · Maps</span><h1>Migration routes</h1>
<p>Northern <a data-go="falcon">merlins</a> leave the tundra and moors in September and follow the coastline south, often travelling with the flocks of small birds they hunt.</p>
<div class="art" style="background-image:url(assets/scenes/lighthouse.jpg)"></div>
<h2>Along the coast</h2>
<p>Headlands and lighthouses concentrate passing birds. Watch for a fast, dark falcon low over the water, quite unlike the hovering <a data-go="kestrel">kestrel</a>.</p>
<h2>Wintering</h2>
<p>Estuaries and salt marshes hold the most birds in winter. Back to the <a data-go="tidings">front page</a>.</p>`,
    },
    tidings: {
      title: "Tidings · front page", url: "tidings.news", color: "#e07b39", l: "T",
      html: `<span class="kicker">Tidings · Thursday</span><h1>Front page</h1>
<ol class="m-news">
<li><a data-go="falcon">Show Tidings: a browser you drive from the home row</a><small>412 points · 188 comments</small></li>
<li><a data-go="rust">Lifetimes explained with one diagram</a><small>301 points · 96 comments</small></li>
<li><a data-go="migration">Tracking falcons along the coast with cheap radio tags</a><small>254 points · 41 comments</small></li>
<li><a data-go="kestrel">Why kestrels can hover and merlins can't be bothered</a><small>198 points · 57 comments</small></li>
<li><a data-go="falcon">Ask Tidings: what's in your dotfiles this year?</a><small>176 points · 320 comments</small></li>
<li><a data-go="rust">A tiny ad blocker in Rust, explained line by line</a><small>142 points · 33 comments</small></li>
<li><a data-go="migration">Painting the northern lights, one brush stroke at a time</a><small>120 points · 18 comments</small></li>
</ol>`,
    },
    rust: {
      title: "Validating references with lifetimes", url: "doc.rust-lang.org/book/lifetimes", color: "#1c1b18", l: "R",
      html: `<span class="kicker">Chapter 10.3</span><h1>Validating references with lifetimes</h1>
<p>Every reference in Rust has a lifetime: the scope for which that reference is valid. Most of the time lifetimes are implicit and inferred, just as most of the time types are inferred.</p>
<h2>Preventing dangling references</h2>
<pre>fn longest&lt;'a&gt;(x: &amp;'a str, y: &amp;'a str) -&gt; &amp;'a str {
    if x.len() &gt; y.len() { x } else { y }
}</pre>
<p>The signature tells Rust that the returned reference lives as long as the shorter of the two arguments. See also <a data-go="tidings">today's discussion</a>.</p>
<h2>Lifetime elision</h2>
<p>The compiler applies three rules to work out lifetimes when there are no explicit annotations. If it still can't decide, it asks you to write them.</p>
<pre>impl&lt;'a&gt; Parser&lt;'a&gt; {
    fn next_token(&amp;mut self) -&gt; Token&lt;'a&gt; { /* … */ }
}</pre>
<p>Back to <a data-go="falcon">something with feathers</a>.</p>`,
    },
    pulls: {
      title: "Pull requests · 3 open", url: "code.work/merlin/pulls", color: "#3e4fb0", l: "P",
      html: `<span class="kicker">Work · Code review</span><h1>Pull requests</h1>
<ol class="m-news">
<li><a data-go="review">Share unchanged tab rows between snapshots</a><small>#812 · ready for review · 2 approvals</small></li>
<li><a data-go="review">Arm housekeeping timers only when there is work</a><small>#809 · draft</small></li>
<li><a data-go="calendar">Release checklist for the next version</a><small>#801 · 5 tasks remaining</small></li>
</ol>`,
    },
    review: {
      title: "#812 Share unchanged tab rows", url: "code.work/merlin/pull/812", color: "#3e4fb0", l: "P",
      html: `<span class="kicker">Pull request #812</span><h1>Share unchanged tab rows between snapshots</h1>
<p>Compare nested records by value so an unchanged tab keeps its object, and its row doesn't render again.</p>
<pre>- if (prev[k] !== next[k]) changed = true;
+ if (!sameValue(prev[k], next[k])) changed = true;</pre>
<p>Fewer renders every time you switch tabs. <a data-go="pulls">Back to pull requests</a> · <a data-go="calendar">calendar</a></p>`,
    },
    calendar: {
      title: "Calendar · Thursday", url: "calendar.work/today", color: "#2f7a83", l: "C",
      html: `<span class="kicker">Work · Thursday 27 November</span><h1>Today</h1>
<ol class="m-news">
<li><a data-go="review">10:00 · Review #812 with the team</a><small>30 min · video call</small></li>
<li><a data-go="pulls">13:30 · Release planning</a><small>45 min · room 2</small></li>
<li><a data-go="rust">16:00 · Reading group: lifetimes</a><small>1 h</small></li>
</ol>`,
    },
  };
  const FAVS = ["tidings", "falcon", "rust", "calendar"];
  const spaces = [
    { name: "Home", icon: "☀︎", cls: "", acct: "you@home", tabs: ["falcon", "tidings", "rust"].map(mkTab), active: 0, closed: [] },
    { name: "Work", icon: "◆", cls: "work", acct: "you@work", tabs: ["pulls", "calendar"].map(mkTab), active: 0, closed: [] },
  ];
  function mkTab(page) { return { page, back: [], fwd: [], scroll: 0 }; }
  const st = { space: 0, mode: "normal", pending: "", split: null, splitDir: "row", focus: 0, sidebar: true, hints: null, hintNew: false, typed: "" };
  const sp = () => spaces[st.space];
  const tab = () => sp().tabs[sp().active];

  const mTabs = $("#mTabs"), mMain = $("#mMain"), mStatus = $("#mStatus"), mUrl = $("#mUrl span"), mFavs = $("#mFavs"), mFoot = $("#mFoot");

  function favicon(p) { const P = PAGES[p]; return `<span class="fi" style="background:${P.color}">${P.l}</span>`; }
  function renderSide() {
    const s = sp();
    mwin.classList.toggle("work", s.cls === "work");
    mFavs.innerHTML = FAVS.map((p) => `<button class="m-fav" type="button" data-fav="${p}" title="${esc(PAGES[p].title)}"><span style="background:${PAGES[p].color}">${PAGES[p].l}</span></button>`).join("");
    mTabs.innerHTML = s.tabs.map((t, i) => `<button class="m-tab${i === s.active ? " on" : ""}" type="button" data-tab="${i}">${t.page === "newtab" ? `<span class="fi" style="background:#6b5bb5">+</span>` : favicon(t.page)}<span class="t">${esc(PAGES[t.page].title)}</span></button>`).join("")
      + `<button class="m-tab m-new" type="button" data-newtab="1"><span class="fi" style="background:transparent;color:inherit;font:400 16px/1 var(--sans)">+</span><span class="t">New Tab</span></button>`;
    mFoot.innerHTML = spaces.map((x, i) => `<button class="m-space${i === st.space ? " on" : ""}" type="button" data-space="${i}" title="${x.name}">${x.icon}</button>`).join("") + `<span class="m-space-name">${esc(s.name)}</span>`;
    mUrl.textContent = PAGES[tab().page].url || "Search or enter address";
  }
  function paneHTML(t) {
    const P = PAGES[t.page];
    if (P.newtab) {
      const d = new Date();
      return `<div class="m-newtab" style="background-image:url(assets/scenes/${st.space ? "tundra" : "alpine"}.jpg)"><div class="clock">${d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}<small>Press <b>o</b> to open a page, or pick a favourite</small></div></div>`;
    }
    return `<div class="m-account"><i></i>${sp().acct}</div><div class="m-scroll"><article class="m-page">${P.html}</article></div>`;
  }
  function renderMain(anim) {
    const s = sp();
    const list = [s.active];
    if (st.split != null && s.tabs[st.split] && st.split !== s.active) list.push(st.split); else st.split = null;
    if (list.length < 2) st.focus = 0;
    mMain.style.flexDirection = st.splitDir === "col" ? "column" : "row";
    mMain.innerHTML = "";
    list.forEach((ti, i) => {
      const pane = el("div", { class: `m-pane${list.length > 1 && st.focus === i ? " focus" : ""}${anim ? " enter" : ""}`, "data-pane": String(ti) }, paneHTML(s.tabs[ti]));
      mMain.append(pane);
      const sc = $(".m-scroll", pane); if (sc) { sc.style.scrollBehavior = "auto"; sc.scrollTop = s.tabs[ti].scroll || 0; requestAnimationFrame(() => (sc.style.scrollBehavior = "")); sc.addEventListener("scroll", () => (s.tabs[ti].scroll = sc.scrollTop), { passive: true }); }
    });
  }
  function render(anim) { renderSide(); renderMain(anim); }
  function focusedTabIndex() { const s = sp(); return st.split != null && st.focus === 1 ? st.split : s.active; }
  function focusedScroller() { const panes = $$(".m-pane", mMain); return $(".m-scroll", panes[st.focus] || panes[0]); }

  let toastT = 0;
  function toast(msg) { $(".m-toast", mwin)?.remove(); clearTimeout(toastT); const t = el("div", { class: "m-toast" }, esc(msg)); mwin.append(t); toastT = setTimeout(() => t.remove(), 1900); }
  function status() {
    let html = "";
    if (st.mode === "hint") html = `<span class="mode">HINT</span><span class="keys">${esc(st.typed)}</span><span>type a label · Esc to cancel</span>`;
    else if (st.pending) html = `<span class="keys">${esc(st.pending)}</span>`;
    mStatus.innerHTML = html;
    mStatus.classList.toggle("show", !!html);
  }

  /* Navigation */
  function navigate(page, newTab) {
    const s = sp();
    if (newTab) { s.tabs.splice(s.active + 1, 0, mkTab(page)); s.active += 1; st.split = null; render(true); toast(`Opened in a new tab`); return; }
    const ti = focusedTabIndex(); const t = s.tabs[ti];
    if (t.page === page) return;
    t.back.push([t.page, t.scroll]); t.fwd = []; t.page = page; t.scroll = 0;
    render(true);
  }
  function goHistory(dir) {
    const t = sp().tabs[focusedTabIndex()];
    const from = dir < 0 ? t.back : t.fwd, to = dir < 0 ? t.fwd : t.back;
    if (!from.length) return toast(dir < 0 ? "No page to go back to" : "No page to go forward to");
    to.push([t.page, t.scroll]); const [p, sc] = from.pop(); t.page = p; t.scroll = sc; render(true);
  }
  function selectTab(i) { const s = sp(); const n = s.tabs.length; s.active = ((i % n) + n) % n; if (st.split === s.active) st.split = null; render(true); }
  function closeTab() {
    const s = sp(); const ti = focusedTabIndex();
    s.closed.push(s.tabs[ti]); s.tabs.splice(ti, 1);
    if (!s.tabs.length) s.tabs.push(mkTab("newtab"));
    if (st.split != null) { if (ti === st.split) st.split = null; else if (ti === s.active) { s.active = st.split > ti ? st.split - 1 : st.split; st.split = null; } else if (st.split > ti) st.split--; }
    if (s.active >= s.tabs.length) s.active = s.tabs.length - 1;
    else if (ti < s.active) s.active--;
    st.focus = 0; render(true); toast("Closed tab · u to reopen");
  }
  function reopen() { const s = sp(); const t = s.closed.pop(); if (!t) return toast("No closed tabs"); s.tabs.splice(s.active + 1, 0, t); s.active++; render(true); }
  function setSpace(i) { st.space = (i + spaces.length) % spaces.length; st.split = null; render(true); toast(`Space: ${sp().name} · signed in as ${sp().acct}`); }
  function split(dir) {
    const s = sp();
    if (s.tabs.length < 2) s.tabs.push(mkTab("tidings"));
    st.split = (s.active + 1) % s.tabs.length; st.splitDir = dir; st.focus = 1; render(true);
  }
  function paneScroll(dy, abs) {
    const sc = focusedScroller(); if (!sc) return;
    if (abs === "top") sc.scrollTop = 0; else if (abs === "bottom") sc.scrollTop = sc.scrollHeight; else sc.scrollTop += dy;
  }

  /* Hints (demo) */
  const ALPHA = "sadfjklewcmpgh";
  function labels(n) {
    let len = 1; while (Math.pow(ALPHA.length, len) < n) len++;
    const out = [];
    for (let i = 0; i < n; i++) { let s = "", x = i; for (let k = 0; k < len; k++) { s = ALPHA[x % ALPHA.length] + s; x = Math.floor(x / ALPHA.length); } out.push(s); }
    return out;
  }
  function visibleIn(r, box) { return r.width > 0 && r.height > 0 && r.bottom > box.top + 2 && r.top < box.bottom - 2 && r.right > box.left && r.left < box.right; }
  function demoHints(newTab) {
    const wr = mwin.getBoundingClientRect();
    const targets = [];
    $$(".m-pane", mMain).forEach((pane) => { const pr = pane.getBoundingClientRect(); $$("a[data-go]", pane).forEach((a) => { const r = a.getClientRects()[0]; if (r && visibleIn(r, pr)) targets.push([a, r]); }); });
    if (st.sidebar) $$(".m-tab, .m-fav", mwin).forEach((b) => { const r = b.getBoundingClientRect(); if (visibleIn(r, wr)) targets.push([b, r]); });
    if (!targets.length) return toast("No links in view");
    const ls = labels(targets.length);
    st.hints = targets.map(([n, r], i) => {
      const h = el("span", { class: "m-hint" }, ls[i]);
      h.style.left = `${r.left - wr.left}px`; h.style.top = `${r.top - wr.top}px`;
      mwin.append(h);
      return { n, label: ls[i], h };
    });
    st.mode = "hint"; st.hintNew = newTab; st.typed = ""; status();
  }
  function hintKey(k) {
    if (k === "Backspace") st.typed = st.typed.slice(0, -1);
    else if (k.length === 1 && ALPHA.includes(k.toLowerCase())) st.typed += k.toLowerCase();
    else return;
    const m = st.hints.filter((h) => h.label.startsWith(st.typed));
    st.hints.forEach((h) => { const ok = h.label.startsWith(st.typed); h.h.style.display = ok ? "" : "none"; if (ok) h.h.innerHTML = `<span class="typed">${st.typed}</span>${h.label.slice(st.typed.length)}`; });
    status();
    if (m.length === 1 && m[0].label === st.typed) { const { n } = m[0]; const nt = st.hintNew; clearHints(); activate(n, nt); }
    else if (!m.length) { clearHints(); toast("No such label"); }
  }
  function clearHints() { (st.hints || []).forEach((h) => h.h.remove()); st.hints = null; st.mode = "normal"; st.typed = ""; status(); }
  function activate(n, newTab) {
    if (n.dataset.go) return navigate(n.dataset.go, newTab);
    if (n.dataset.tab) return selectTab(+n.dataset.tab);
    if (n.dataset.fav) return navigate(n.dataset.fav, newTab);
    if (n.dataset.newtab) return openPalette("open-new");
    if (n.dataset.space) return setSpace(+n.dataset.space);
  }

  /* Palette */
  const COMMANDS = [
    ["Split side by side", "⌃W v", () => split("row")], ["Split stacked", "⌃W s", () => split("col")], ["Close split", "⌃W o", () => { st.split = null; render(true); }],
    ["New tab", "t", () => openPalette("open-new")], ["Close tab", "d", closeTab], ["Reopen closed tab", "u", reopen],
    ["Next space", "", () => setSpace(st.space + 1)], ["Previous space", "", () => setSpace(st.space - 1)],
    ["Hide or show the tabs", "⌘S", () => toggleSidebar()], ["Copy URL", "yy", () => copyUrl()], ["Back", "H", () => goHistory(-1)], ["Forward", "L", () => goHistory(1)],
    ["Show every key", "?", () => help()], ["Reload", "r", () => { render(true); toast("Reloaded"); }],
  ];
  function fuzzy(q, s) {
    if (!q) return { score: 0, html: esc(s) };
    const lo = s.toLowerCase(); let qi = 0, score = 0, last = -2, out = "";
    for (let i = 0; i < s.length; i++) {
      if (qi < q.length && lo[i] === q[qi]) { score += last === i - 1 ? 3 : 1; if (i === 0 || s[i - 1] === " ") score += 2; last = i; qi++; out += `<b>${esc(s[i])}</b>`; }
      else out += esc(s[i]);
    }
    return qi === q.length ? { score, html: out } : null;
  }
  function openPalette(kind) {
    closeOverlays();
    st.mode = "palette";
    const back = el("div", { class: "m-palette-back" });
    const box = el("div", { class: "m-palette", role: "dialog", "aria-label": "Command palette" });
    const placeholder = kind === "tabs" ? "Switch to a tab…" : kind?.startsWith("open") ? "Open a page or search…" : "Type a command, a tab or a page…";
    const inp = el("input", { type: "text", placeholder, "aria-label": placeholder, spellcheck: "false", autocomplete: "off" });
    const ul = el("ul", { role: "listbox" });
    box.append(inp, ul); back.append(box); mwin.append(back);
    let items = [], sel = 0;
    const s = sp();
    const pool = () => {
      const out = [];
      if (!kind || kind === "tabs") s.tabs.forEach((t, i) => out.push({ tag: "tab", text: PAGES[t.page].title, k: "", run: () => selectTab(i) }));
      if (!kind || kind.startsWith("open")) Object.keys(PAGES).filter((p) => p !== "newtab").forEach((p) => out.push({ tag: "open", text: `${PAGES[p].title} — ${PAGES[p].url}`, k: "", run: () => (kind === "open-new" ? openNewWith(p) : navigate(p, false)) }));
      if (!kind) COMMANDS.forEach(([t, k, run]) => out.push({ tag: "cmd", text: t, k, run }));
      return out;
    };
    const draw = () => {
      const q = inp.value.trim().toLowerCase();
      items = pool().map((it) => ({ ...it, m: fuzzy(q, it.text) })).filter((it) => it.m).sort((a, b) => b.m.score - a.m.score).slice(0, 8);
      sel = Math.min(sel, Math.max(0, items.length - 1));
      ul.innerHTML = items.length ? items.map((it, i) => `<li role="option" class="${i === sel ? "on" : ""}" data-i="${i}"><span class="tag">${it.tag}</span><span>${it.m.html}</span>${it.k ? `<span class="k">${it.k.split(" ").map((x) => `<kbd>${esc(x)}</kbd>`).join("")}</span>` : ""}</li>`).join("")
        : `<li style="color:#8a8373">Search the web for “${esc(inp.value)}”</li>`;
    };
    const run = (i) => { const it = items[i]; closeOverlays(); mwin.focus({ preventScroll: true }); if (it) it.run(); else if (inp.value.trim()) toast(`Searching for “${inp.value.trim()}”`); };
    inp.addEventListener("input", () => { sel = 0; draw(); });
    inp.addEventListener("keydown", (e) => {
      e.stopPropagation();
      if (e.key === "Escape") { e.preventDefault(); closeOverlays(); mwin.focus({ preventScroll: true }); }
      else if (e.key === "ArrowDown" || (e.ctrlKey && e.key === "n") || (e.key === "Tab" && !e.shiftKey)) { e.preventDefault(); sel = Math.min(items.length - 1, sel + 1); draw(); }
      else if (e.key === "ArrowUp" || (e.ctrlKey && e.key === "p") || (e.key === "Tab" && e.shiftKey)) { e.preventDefault(); sel = Math.max(0, sel - 1); draw(); }
      else if (e.key === "Enter") { e.preventDefault(); run(sel); }
    });
    ul.addEventListener("click", (e) => { const li = e.target.closest("li[data-i]"); if (li) run(+li.dataset.i); });
    back.addEventListener("mousedown", (e) => { if (e.target === back) { e.preventDefault(); closeOverlays(); mwin.focus({ preventScroll: true }); } });
    draw();
    inp.focus({ preventScroll: true });
  }
  function openNewWith(p) { const s = sp(); s.tabs.splice(s.active + 1, 0, mkTab(p)); s.active++; st.split = null; render(true); }
  function closeOverlays() { $$(".m-palette-back, .m-help, .m-which", mwin).forEach((n) => n.remove()); if (st.mode === "palette" || st.mode === "help") st.mode = "normal"; if (st.hints) clearHints(); }
  function help() {
    closeOverlays(); st.mode = "help";
    const rows = [["f", "Follow a link"], ["F", "Open link in new tab"], ["j k", "Scroll"], ["gg G", "Top / bottom"], ["J K", "Next / previous tab"], ["H L", "Back / forward"],
      ["t", "New tab"], ["o", "Open a page"], ["b", "Switch tab"], ["d", "Close tab"], ["u", "Reopen tab"], ["yy", "Copy URL"],
      [": ⌘K", "Palette"], ["⌃W v", "Split side by side"], ["⌃W s", "Split stacked"], ["⌃W w", "Other split"], ["⌃W o", "Close split"], ["⌘S", "Hide the tabs"], ["Esc", "Back to Normal"]];
    const h = el("div", { class: "m-help" }, `<h3>Keys in this demo</h3><dl>${rows.map(([k, d]) => `<div><dt>${k.split(" ").map((x) => `<kbd>${esc(x)}</kbd>`).join("")}</dt><dd>${esc(d)}</dd></div>`).join("")}</dl><p style="margin-top:22px;color:#8a8373;font-size:13px">Merlin has many more: marks, macros, Visual mode, page outlines, spaces and the merlin CLI. Press Esc to close.</p>`);
    mwin.append(h);
  }
  function toggleSidebar() { st.sidebar = !st.sidebar; mwin.classList.toggle("nosidebar", !st.sidebar); toast(st.sidebar ? "Tabs shown" : "Tabs hidden · ⌘S to bring them back"); }
  function copyUrl() { const u = "https://" + (PAGES[sp().tabs[focusedTabIndex()].page].url || ""); navigator.clipboard?.writeText(u).catch(() => {}); toast(`Copied ${u.replace("https://", "")}`); }

  let whichT = 0;
  function showWhich(prefix) {
    clearTimeout(whichT);
    whichT = setTimeout(() => {
      if (st.pending !== prefix) return;
      const MAP = { g: [["g", "Top of page"], ["O", "Page outline"], ["e", "Edit field in your editor"], ["w", "Spaces"], ["f", "Peek at a link"], ["i", "Focus a text field"]],
        "⌃W": [["v", "Split side by side"], ["s", "Split stacked"], ["w", "Other split"], ["o", "Close split"]],
        y: [["y", "Copy URL"], ["M", "Copy page as Markdown"], ["f", "Copy a link"], ["c", "Copy a code block"]] };
      const w = el("div", { class: "m-which" }, (MAP[prefix] || []).map(([k, d]) => `<kbd>${esc(k)}</kbd><span>${esc(d)}</span>`).join(""));
      $(".m-which", mwin)?.remove(); mwin.append(w);
    }, 380);
  }
  function setPending(p) { st.pending = p; $(".m-which", mwin)?.remove(); status(); if (p) showWhich(p); }

  function demoKey(k) {
    // k is a normalised key: "f", "J", "Escape", "C-w", "M-k", "M-s"
    if (k === "Escape") { closeOverlays(); setPending(""); return true; }
    if (st.mode === "hint") { hintKey(k); return true; }
    if (st.mode === "help") { closeOverlays(); return true; }
    if (st.mode === "palette") return false;

    if (st.pending === "g") {
      setPending("");
      if (k === "g") paneScroll(0, "top");
      else if (k === "O") toast("Outline: try it in Merlin, it lists every heading");
      else if (k === "e") toast("Opens the focused field in Neovim");
      else if (k === "w") setSpace(st.space + 1);
      else if (k === "f") toast("Peek opens a link in a floating card");
      else if (k === "i") toast("No text fields on this page");
      return true;
    }
    if (st.pending === "⌃W") {
      setPending("");
      if (k === "v") split("row"); else if (k === "s") split("col");
      else if (k === "o") { st.split = null; render(true); }
      else if (k === "w" || k === "C-w") { if (st.split != null) { st.focus = 1 - st.focus; renderMain(false); } }
      return true;
    }
    if (st.pending === "y") { setPending(""); if (k === "y") copyUrl(); else if (k === "M") toast("Copied the page as Markdown"); return true; }

    switch (k) {
      case "f": demoHints(false); break;
      case "F": demoHints(true); break;
      case "j": paneScroll(80); break;
      case "k": paneScroll(-80); break;
      case "C-d": paneScroll(220); break;
      case "C-u": paneScroll(-220); break;
      case "G": paneScroll(0, "bottom"); break;
      case "J": selectTab(sp().active + 1); break;
      case "K": selectTab(sp().active - 1); break;
      case "H": goHistory(-1); break;
      case "L": goHistory(1); break;
      case "d": closeTab(); break;
      case "u": reopen(); break;
      case "r": render(true); toast("Reloaded"); break;
      case "t": openPalette("open-new"); break;
      case "o": openPalette("open"); break;
      case "b": openPalette("tabs"); break;
      case ":": case "M-k": openPalette(); break;
      case "?": help(); break;
      case "M-s": toggleSidebar(); break;
      case "g": case "y": setPending(k); break;
      case "C-w": setPending("⌃W"); break;
      default: return false;
    }
    return true;
  }

  // Mouse in the demo
  mwin.addEventListener("click", (e) => {
    if (e.target.closest("#mCover")) { mwin.focus({ preventScroll: true }); return; }
    const n = e.target.closest("a[data-go], [data-tab], [data-fav], [data-newtab], [data-space]");
    if (n) { e.preventDefault(); if (st.hints) clearHints(); activate(n, e.metaKey); }
    const pane = e.target.closest(".m-pane");
    if (pane && st.split != null) { const i = $$(".m-pane", mMain).indexOf(pane); if (i !== st.focus) { st.focus = i; $$(".m-pane", mMain).forEach((p, j) => p.classList.toggle("focus", j === i)); } }
    if (!mwin.contains(document.activeElement) || document.activeElement === document.body) mwin.focus({ preventScroll: true });
  });
  mwin.addEventListener("focusin", () => mwin.classList.add("live"));
  mwin.addEventListener("focusout", (e) => { if (!mwin.contains(e.relatedTarget)) { mwin.classList.remove("live"); if (st.hints) clearHints(); setPending(""); } });

  // On-screen keys
  const DK = [["f", "Hints", ["f"]], ["j", "Down", ["j"]], ["k", "Up", ["k"]], ["J", "Next tab", ["J"]], ["K", "Prev tab", ["K"]], ["H", "Back", ["H"]],
    ["t", "New tab", ["t"]], ["d", "Close", ["d"]], ["u", "Reopen", ["u"]], ["⌘K", "Palette", ["M-k"]], ["⌃W v", "Split", ["C-w", "v"]], ["⌃W o", "Unsplit", ["C-w", "o"]],
    ["g w", "Next space", ["g", "w"]], ["⌘S", "Hide tabs", ["M-s"]], ["?", "All keys", ["?"]], ["Esc", "Cancel", ["Escape"]]];
  const dkWrap = $("#demoKeys");
  DK.forEach(([cap, label, seq]) => {
    const b = el("button", { class: "dk", type: "button" }, `${cap.split(" ").map((c) => `<kbd>${esc(c)}</kbd>`).join("")}${esc(label)}`);
    b.addEventListener("mousedown", (e) => e.preventDefault());
    b.addEventListener("click", () => {
      b.classList.remove("hit"); void b.offsetWidth; b.classList.add("hit");
      mwin.focus({ preventScroll: true });
      if (mwin.getBoundingClientRect().top < 0 || mwin.getBoundingClientRect().bottom > innerHeight) mwin.scrollIntoView({ behavior: "smooth", block: "center" });
      seq.forEach((k) => demoKey(k));
    });
    dkWrap.append(b);
  });

  render(false);

  /* =====================================================================
     Site-wide keys: f for hints, j/k to scroll, gg/G, ?
     ===================================================================== */
  const site = { hints: null, typed: "", newTab: false, pending: "", badge: null };
  function siteHints(newTab) {
    const vw = innerWidth, vh = innerHeight;
    const nodes = $$("a[href], button, summary, #mwin").filter((n) => {
      if (n.closest("#mwin") && n !== mwin) return false;
      if (n.closest(".try-f")) return false;
      const r = n.getBoundingClientRect();
      if (!(r.width > 2 && r.height > 2 && r.bottom > 0 && r.top < vh && r.right > 0 && r.left < vw)) return false;
      const cs = getComputedStyle(n); if (cs.visibility === "hidden" || +cs.opacity === 0) return false;
      const x = Math.min(vw - 1, Math.max(0, r.left + Math.min(10, r.width / 2))), y = Math.min(vh - 1, Math.max(0, r.top + Math.min(10, r.height / 2)));
      const top = document.elementFromPoint(x, y);
      return top && (n === top || n.contains(top) || top.contains(n));
    });
    if (!nodes.length) return;
    const ls = labels(nodes.length);
    site.hints = nodes.map((n, i) => {
      const r = n.getBoundingClientRect();
      const h = el("span", { class: "s-hint" }, ls[i]);
      h.style.left = `${r.left + scrollX - 4}px`; h.style.top = `${r.top + scrollY - 8}px`;
      document.body.append(h);
      return { n, label: ls[i], h };
    });
    site.typed = ""; site.newTab = newTab;
    site.badge = el("div", { class: "s-mode" }, newTab ? "HINT · new tab" : "HINT"); document.body.append(site.badge);
    dismissTry();
  }
  function siteClear() { (site.hints || []).forEach((h) => h.h.remove()); site.hints = null; site.badge?.remove(); site.badge = null; }
  function siteHintKey(k) {
    if (k === "Backspace") site.typed = site.typed.slice(0, -1);
    else if (k.length === 1 && ALPHA.includes(k.toLowerCase())) site.typed += k.toLowerCase();
    else return;
    const m = site.hints.filter((h) => h.label.startsWith(site.typed));
    site.hints.forEach((h) => { const ok = h.label.startsWith(site.typed); h.h.style.display = ok ? "" : "none"; if (ok) h.h.innerHTML = `<span class="typed">${site.typed}</span>${h.label.slice(site.typed.length)}`; });
    if (m.length === 1 && m[0].label === site.typed) {
      const { n } = m[0]; const nt = site.newTab; siteClear();
      if (n === mwin) { mwin.scrollIntoView({ behavior: "smooth", block: "center" }); mwin.focus({ preventScroll: true }); return; }
      if (nt && n.tagName === "A" && !n.getAttribute("href").startsWith("#")) { window.open(n.href, "_blank", "noopener"); return; }
      n.focus({ preventScroll: true }); n.click();
    } else if (!m.length) siteClear();
  }
  function siteToast(msg) { $(".s-toast")?.remove(); const t = el("div", { class: "s-toast" }, msg); document.body.append(t); setTimeout(() => t.remove(), 2300); }

  function norm(e) {
    if (e.key === "Escape" || e.key === "Backspace") return e.key;
    if (e.metaKey && !e.ctrlKey && !e.altKey) { const k = e.key.toLowerCase(); return k === "k" || k === "s" ? `M-${k}` : null; }
    if (e.ctrlKey && !e.metaKey && !e.altKey) { const k = e.key.toLowerCase(); return ["w", "d", "u"].includes(k) ? `C-${k}` : null; }
    if (e.altKey || e.metaKey || e.ctrlKey) return null;
    return e.key.length === 1 ? e.key : null;
  }

  document.addEventListener("keydown", (e) => {
    const t = e.target;
    if (t && (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName))) return;
    const k = norm(e);
    if (!k) return;
    // The demo window owns keys while it is focused
    if (mwin.contains(document.activeElement) && document.activeElement.tagName !== "INPUT") {
      if (demoKey(k)) e.preventDefault();
      return;
    }
    if (site.hints) { e.preventDefault(); if (k === "Escape") siteClear(); else siteHintKey(k); return; }
    if (k.startsWith("M-") || k.startsWith("C-")) {
      if (k === "C-d") { scrollBy0(innerHeight / 2); e.preventDefault(); }
      else if (k === "C-u") { scrollBy0(-innerHeight / 2); e.preventDefault(); }
      return;
    }
    if (site.pending === "g") { site.pending = ""; if (k === "g") { scrollTo({ top: 0, behavior: "smooth" }); e.preventDefault(); } return; }
    switch (k) {
      case "f": siteHints(false); break;
      case "F": siteHints(true); break;
      case "j": scrollBy0(90); break;
      case "k": scrollBy0(-90); break;
      case "G": scrollTo({ top: document.body.scrollHeight, behavior: "smooth" }); break;
      case "g": site.pending = "g"; setTimeout(() => (site.pending = ""), 900); break;
      case "?": siteToast(`<kbd>f</kbd> follow a link &nbsp; <kbd>j</kbd><kbd>k</kbd> scroll &nbsp; <kbd>gg</kbd><kbd>G</kbd> top and bottom`); break;
      default: return;
    }
    e.preventDefault();
  });
  function scrollBy0(dy) { scrollBy({ top: dy, behavior: reduced ? "auto" : "smooth" }); }
  addEventListener("resize", () => { if (site.hints) siteClear(); if (st.hints) clearHints(); });
  addEventListener("scroll", () => { if (site.hints) siteClear(); }, { passive: true });

  /* "Press f" nudge */
  const tryF = $("#tryF");
  let tryDismissed = false;
  try { tryDismissed = localStorage.getItem("merlin-site-tryf") === "1"; } catch { /* storage unavailable */ }
  function dismissTry() { tryF.classList.remove("show"); tryDismissed = true; try { localStorage.setItem("merlin-site-tryf", "1"); } catch { /* ignore */ } }
  $("#tryFx").addEventListener("click", dismissTry);
  if (!tryDismissed) setTimeout(() => { if (!tryDismissed && !matchMedia("(hover: none)").matches) tryF.classList.add("show"); }, 3500);
  addEventListener("scroll", () => { if (!tryDismissed && scrollY > innerHeight * 1.5) tryF.classList.remove("show"); }, { passive: true });
})();
