const menu = document.querySelector(".menu-button");
const navigation = document.querySelector("#navigation");
function toggleMenu(open) {
  menu.setAttribute("aria-expanded", String(open));
  menu.setAttribute(
    "aria-label",
    open ? "Close navigation" : "Open navigation"
  );
  navigation.classList.toggle("open", open);
}
menu.addEventListener("click", () =>
  toggleMenu(menu.getAttribute("aria-expanded") === "false")
);
navigation.addEventListener("click", () => toggleMenu(false));
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && menu.getAttribute("aria-expanded") === "true") {
    toggleMenu(false);
    menu.focus();
  }
});

const navLinks = [...navigation.querySelectorAll("a")];
const navSections = [
  document.querySelector(".hero"),
  document.querySelector("#demo"),
  document.querySelector("#benchmarks")
];
function markSection() {
  let active = 0;
  navSections.forEach((section, index) => {
    if (section.getBoundingClientRect().top <= window.innerHeight * 0.42)
      active = index;
  });
  navLinks.forEach((link, index) => {
    if (
      index === active &&
      document.querySelector("#install").getBoundingClientRect().top >
        window.innerHeight * 0.42
    )
      link.setAttribute("aria-current", "location");
    else link.removeAttribute("aria-current");
  });
}
const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
const art = document.querySelector(".hero-art");
let scrollQueued = false;
function onScroll() {
  if (scrollQueued) return;
  scrollQueued = true;
  requestAnimationFrame(() => {
    markSection();
    art.style.translate =
      window.innerWidth > 620 && !reducedMotion.matches
        ? "0 " + Math.min(window.scrollY * 0.14, 82) + "px"
        : "";
    scrollQueued = false;
  });
}
window.addEventListener("scroll", onScroll, { passive: true });
window.addEventListener("resize", onScroll);
reducedMotion.addEventListener("change", onScroll);
onScroll();

const icon = (name) =>
  '<svg aria-hidden="true"><use href="#' + name + '"/></svg>';
const entries = [
  {
    tab: "Field guide",
    title: "The field guide",
    place: "Landscape journal",
    art: "alpine",
    path: "journal",
    icon: "book"
  },
  {
    tab: "Alpine peaks",
    title: "Alpine peaks",
    place: "The mountains",
    art: "alpine",
    path: "alpine-peaks",
    icon: "peak"
  },
  {
    tab: "Moorland",
    title: "The open moor",
    place: "The moorlands",
    art: "moor",
    path: "moorland",
    icon: "leaf"
  },
  {
    tab: "Night watch",
    title: "Under the stars",
    place: "The high eyrie",
    art: "eyrie",
    path: "night-watch",
    icon: "moon"
  }
];
const labels = ["A", "S", "D"];
const browser = document.querySelector("#browser");
const pages = document.querySelector("#pages");
const tabs = document.querySelector("#demo-tabs");
const prompt = document.querySelector("#demo-prompt");
const lessons = [...document.querySelectorAll("[data-lesson]")];
let lesson = "hints",
  tab = 0,
  hints = false,
  split = false,
  splitPrefix = false;
let feedback = "";
function keyButton(command, label) {
  return (
    '<button type="button" data-command="' +
    command +
    '">' +
    label +
    "</button>"
  );
}
function pageMarkup(index, primary) {
  const entry = entries[index];
  const links =
    primary && !split
      ? '<div class="scene-links">' +
        entries
          .slice(1)
          .map(
            (item, i) =>
              '<button data-destination="' +
              (i + 1) +
              '">' +
              (hints ? '<b class="hint-key">' + labels[i] + "</b>" : "") +
              item.tab +
              "</button>"
          )
          .join("") +
        "</div>"
      : "";
  return (
    '<article class="field-page" style="--scene:url(assets/' +
    entry.art +
    '.webp)"><div><span>' +
    entry.place.toUpperCase() +
    "</span><h3>" +
    entry.title +
    "</h3>" +
    links +
    "</div></article>"
  );
}
function promptMarkup() {
  if (lesson === "tabs")
    return (
      "Try " +
      keyButton("next", "J") +
      " for the next tab or " +
      keyButton("prev", "K") +
      " for the previous tab."
    );
  if (lesson === "split") {
    if (split)
      return (
        "Two pages, side by side. " +
        keyButton("unsplit", "Close split") +
        " to return to one page."
      );
    if (splitPrefix)
      return "Now press " + keyButton("v", "V") + " to open a vertical split.";
    return (
      "Press " +
      keyButton("prefix", "Ctrl + W") +
      " then " +
      keyButton("v", "V") +
      " to split the view."
    );
  }
  if (hints)
    return (
      "Choose a label " +
      labels.map((label, i) => keyButton("link" + i, label)).join(" ") +
      " or press " +
      keyButton("cancel", "Esc") +
      " to cancel."
    );
  return (
    "Press " +
    keyButton("hints", "f") +
    " to label the links, then type a label to follow it."
  );
}
function render() {
  tabs.innerHTML = entries
    .map(
      (item, i) =>
        '<button aria-label="' +
        item.tab +
        '" aria-pressed="' +
        (i === tab) +
        '" data-tab="' +
        i +
        '">' +
        icon(item.icon) +
        "<span>" +
        item.tab +
        "</span></button>"
    )
    .join("");
  pages.classList.toggle("split", split);
  pages.innerHTML =
    pageMarkup(tab, true) + (split ? pageMarkup(tab === 3 ? 1 : 3, false) : "");
  document.querySelector("#address").textContent =
    "fieldguide.local / " + entries[tab].path;
  document.querySelector("#mode").textContent = hints ? "Hint" : "Normal";
  lessons.forEach((button) =>
    button.setAttribute(
      "aria-pressed",
      String(button.dataset.lesson === lesson)
    )
  );
  prompt.innerHTML =
    icon("key") +
    "<span>" +
    (feedback ? feedback + " " : "") +
    promptMarkup() +
    "</span>";
}
function selectLesson(value) {
  lesson = value;
  tab = value === "split" ? 1 : 0;
  hints = split = splitPrefix = false;
  feedback = "";
  render();
  browser.focus({ preventScroll: true });
}
function selectTab(index) {
  tab = index;
  hints = false;
  splitPrefix = false;
  feedback = "Opened " + entries[tab].tab + ".";
  render();
  browser.focus({ preventScroll: true });
}
function run(command) {
  feedback = "";
  if (command === "next" || command === "prev") {
    lesson = "tabs";
    split = false;
    selectTab(
      (tab + (command === "next" ? 1 : entries.length - 1)) % entries.length
    );
    return;
  }
  if (command.startsWith("link")) {
    selectTab(Number(command.slice(4)) + 1);
    return;
  }
  if (command === "hints") {
    lesson = "hints";
    hints = true;
    split = splitPrefix = false;
  }
  if (command === "cancel") {
    hints = splitPrefix = false;
  }
  if (command === "prefix") {
    lesson = "split";
    splitPrefix = true;
    hints = false;
  }
  if (command === "v") {
    lesson = "split";
    split = true;
    splitPrefix = hints = false;
  }
  if (command === "unsplit") {
    split = splitPrefix = false;
  }
  render();
  browser.focus({ preventScroll: true });
}
lessons.forEach((button) =>
  button.addEventListener("click", () => selectLesson(button.dataset.lesson))
);
document
  .querySelector("#reset-demo")
  .addEventListener("click", () => selectLesson("hints"));
tabs.addEventListener("click", (event) => {
  const button = event.target.closest("[data-tab]");
  if (button) selectTab(Number(button.dataset.tab));
});
pages.addEventListener("click", (event) => {
  const button = event.target.closest("[data-destination]");
  if (button) selectTab(Number(button.dataset.destination));
});
prompt.addEventListener("click", (event) => {
  const button = event.target.closest("[data-command]");
  if (button) run(button.dataset.command);
});
document.querySelector("#demo").addEventListener("keydown", (event) => {
  const key = event.key;
  let command;
  if (
    event.ctrlKey &&
    !event.metaKey &&
    !event.altKey &&
    key.toLowerCase() === "w"
  )
    command = "prefix";
  else if (event.ctrlKey || event.metaKey || event.altKey) return;
  else if (key === "Escape") command = "cancel";
  else if (hints && labels.includes(key.toUpperCase()))
    command = "link" + labels.indexOf(key.toUpperCase());
  else if (key === "f") command = "hints";
  else if (key === "J") command = "next";
  else if (key === "K") command = "prev";
  else if (splitPrefix && key.toLowerCase() === "v") command = "v";
  if (command) {
    event.preventDefault();
    run(command);
  }
});
render();
const metrics = {
  newtab: {
    title: "New tab to first paint",
    method: "Median of six new tabs",
    unit: "ms",
    values: [89.3, 122.7, 135.6, 358]
  },
  switching: {
    title: "Switch between 20 loaded tabs",
    method: "Median of twelve tab switches",
    unit: "ms",
    values: [13, 13, 28.5, 28]
  },
  launch: {
    title: "Link launch to first paint",
    method: "Median of three launches with warm file caches",
    unit: "ms",
    values: [619, 793, 5005, 1135]
  },
  memory20: {
    title: "Memory with 20 loaded tabs",
    method: "Whole browser and helper processes",
    unit: "MiB",
    values: [789.4, 1023, 1377.3, 998.2]
  },
  memory100: {
    title: "Memory with 100 loaded tabs",
    method: "Whole browser and helper processes",
    unit: "MiB",
    values: [2579.4, 2836.4, 4146.6, 1267.7]
  }
};
const rows = [...document.querySelectorAll(".bar-row")];
document.querySelector("#metric").addEventListener("change", (event) => {
  const metric = metrics[event.target.value];
  document.querySelector("#metric-title").textContent = metric.title;
  document.querySelector("#metric-description").textContent =
    metric.method + " · Lower is better";
  const max = Math.max(...metric.values);
  rows.forEach((row, index) => {
    const value = metric.values[index];
    row
      .querySelector("i")
      .style.setProperty("--length", (value / max) * 100 + "%");
    row.querySelector("strong").textContent =
      value.toLocaleString("en-US") + " " + metric.unit;
  });
});
