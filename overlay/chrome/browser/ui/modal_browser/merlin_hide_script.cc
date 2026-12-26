// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#include "chrome/browser/ui/modal_browser/merlin_hide_script.h"

namespace modal_browser {

// Runs in Chrome's isolated world of the page's main document, where the page
// can't see or call it. It draws the letters and the frame in a closed shadow
// tree, chooses the block under the pointer, and describes a block with a
// selector that still finds it after a reload. It hides nothing itself: the
// browser keeps the selector and gives every open page of the site the new
// list (merlin_adblock Agent::SetHidden).
const char kHideScript[] = R"JS(
(globalThis.__merlinHide ??= (() => {
  const KINDS = {IFRAME: 'Frame', IMG: 'Picture', PICTURE: 'Picture', SVG: 'Picture', VIDEO: 'Video', AUDIO: 'Sound',
    NAV: 'Menu', HEADER: 'Header', FOOTER: 'Footer', ASIDE: 'Side column', FORM: 'Form', DIALOG: 'Pop-up',
    ARTICLE: 'Article', FIGURE: 'Picture', TABLE: 'Table', UL: 'List', OL: 'List', BUTTON: 'Button', INPUT: 'Field'};
  const ROLES = {navigation: 'Menu', banner: 'Header', contentinfo: 'Footer', complementary: 'Side column',
    dialog: 'Pop-up', alertdialog: 'Pop-up', search: 'Search', list: 'List'};
  const LEAST = {width: 28, height: 14}, MOST_LETTERS = 26;
  let host = null, shield, frame, name, tags = [], keys = '', marked = null, trail = [], point = null, waiting = 0;
  const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

  // -- Which block -----------------------------------------------------------
  const rect = (el) => el.getBoundingClientRect();
  const seen = (el) => {
    const r = rect(el);
    if (r.width < LEAST.width || r.height < LEAST.height) return null;
    const left = Math.max(r.left, 0), top = Math.max(r.top, 0);
    const right = Math.min(r.right, innerWidth), bottom = Math.min(r.bottom, innerHeight);
    if (right - left < LEAST.width || bottom - top < LEAST.height) return null;
    const style = getComputedStyle(el);
    if (style.visibility === 'hidden' || style.opacity === '0' || style.display === 'contents') return null;
    return {left, top, width: right - left, height: bottom - top, area: (right - left) * (bottom - top), style};
  };
  const isRoot = (el) => !el || el === document.documentElement || el === document.body;
  const sameBox = (a, b) => {
    const p = rect(a), q = rect(b);
    return Math.abs(p.left - q.left) < 3 && Math.abs(p.top - q.top) < 3 &&
        Math.abs(p.width - q.width) < 6 && Math.abs(p.height - q.height) < 6;
  };
  // The outermost element with the same box: hiding an inner one would leave
  // its empty frame behind.
  const whole = (el) => {
    while (!isRoot(el.parentElement) && sameBox(el, el.parentElement)) el = el.parentElement;
    return el;
  };
  const inline = (el) => getComputedStyle(el).display.startsWith('inline') && !/^(IMG|VIDEO|IFRAME|BUTTON|INPUT)$/.test(el.tagName);
  const under = (x, y) => {
    for (const el of document.elementsFromPoint(x, y)) {
      if (el === host || isRoot(el)) continue;
      return el;
    }
    return null;
  };
  // The smallest thing worth hiding at a point: not a word or an icon, but
  // the box it sits in.
  const blockAt = (x, y) => {
    let el = under(x, y);
    if (!el) return null;
    while (!isRoot(el.parentElement)) {
      const r = rect(el);
      if (!inline(el) && !(el instanceof SVGElement && el.tagName !== 'svg') && r.width >= 40 && r.height >= 20) break;
      el = el.parentElement;
    }
    return isRoot(el) ? null : whole(el);
  };
  const floats = (style) => style.position === 'fixed' || style.position === 'sticky';
  // Splits the page into the blocks a person sees, for the letters: what
  // floats over it first, then its parts from the top.
  const blocks = () => {
    const found = [], taken = new Set(), view = innerWidth * innerHeight;
    const add = (el) => {
      el = whole(el);
      if (taken.has(el) || isRoot(el)) return;
      for (const other of taken) if (other.contains(el)) return;
      taken.add(el); found.push(el);
    };
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_ELEMENT);
    for (let el = walk.nextNode(), n = 0; el && n < 6000; el = walk.nextNode(), ++n) {
      const style = getComputedStyle(el);
      if (!floats(style)) continue;
      const r = seen(el);
      // A full-page layer that only holds the pop-up in it.
      if (r && (r.area < view * 0.9 || style.backgroundColor !== 'rgba(0, 0, 0, 0)')) add(el);
    }
    const split = (el, depth) => {
      const r = seen(el);
      if (!r || taken.has(el)) return;
      const kids = [...el.children].filter((kid) => !/^(SCRIPT|STYLE|LINK|BR|TEMPLATE)$/.test(kid.tagName) && seen(kid));
      const landmark = /^(ASIDE|NAV|FORM|FIGURE|IFRAME|VIDEO|DIALOG|ARTICLE)$/.test(el.tagName) || el.id && r.area < view * 0.25;
      const big = r.area > view * 0.3 || r.height > innerHeight * 0.6;
      if (depth > 12 || !kids.length || !big && (landmark || kids.length > 1)) {
        if (el !== document.body) add(el);
        return;
      }
      for (const kid of kids) split(kid, depth + 1);
    };
    split(document.body, 0);
    return found.slice(0, Math.min(MOST_LETTERS, keys.length));
  };

  // -- What to call it, and how to find it again -----------------------------
  const tidy = (text) => {
    text = (text || '').replace(/\s+/g, ' ').trim();
    return text.length > 48 ? text.slice(0, 47).trimEnd() + '…' : text;
  };
  const label = (el) => {
    const heading = el.matches('h1,h2,h3,h4,h5,h6') ? el : el.querySelector('h1,h2,h3,h4,h5,h6,[role=heading]');
    const own = tidy(el.getAttribute('aria-label')) || tidy(heading?.textContent);
    if (own) return own;
    if (el.tagName === 'IFRAME') {
      try { return 'Frame from ' + new URL(el.src).hostname.replace(/^www\./, ''); } catch { return 'Frame'; }
    }
    const kind = ROLES[el.getAttribute('role')] || KINDS[el.tagName.toUpperCase()];
    if (kind && kind !== 'Article' && kind !== 'Button') return tidy(el.getAttribute('alt')) || kind;
    const text = tidy(el.innerText);
    if (text) return text;
    return el.querySelector('img,svg,video,picture') ? 'Picture' : 'Block';
  };
  // Names a build made up change with the next build.
  const lasting = (word) => word && word.length < 64 && !/\d{3,}/.test(word) &&
      !/(^|[-_])(?=[a-z0-9]*\d)(?=[a-z0-9]*[a-z])[a-z0-9]{5,}$/i.test(word) &&
      !/^(css|sc|jsx|svelte|emotion)-/i.test(word) && !/^[a-zA-Z]{1,3}$/.test(word);
  const PASSING = /^(is-|has-|js-)|(active|open|opened|show|shown|visible|hidden|hover|focus|loaded|loading|selected|current|expanded|collapsed|animat|enter|leave)/i;
  const only = (selector, el) => {
    try { const all = document.querySelectorAll(selector); return all.length === 1 && all[0] === el; } catch { return false; }
  };
  const q = (value) => '"' + value.replace(/["\\]/g, '\\$&').replace(/[\n\r\f{}]/g, ' ') + '"';
  // The ways to name `el` alone, the longest lasting first.
  const names = (el) => {
    const tag = CSS.escape(el.localName), list = [];
    if (lasting(el.id)) list.push('#' + CSS.escape(el.id));
    for (const at of ['data-testid', 'data-test', 'data-component', 'data-module', 'name', 'aria-label', 'role']) {
      const value = el.getAttribute(at);
      if (value && value.length < 80 && !/[{}]/.test(value)) list.push(`${tag}[${at}=${q(value)}]`);
    }
    if (el.localName === 'iframe' && el.src) {
      try { const from = new URL(el.src); if (from.hostname) list.push(`iframe[src*=${q(from.hostname + from.pathname.slice(0, 40))}]`); } catch {}
    }
    const classes = [...el.classList].filter((c) => lasting(c) && !PASSING.test(c)).slice(0, 4);
    for (let n = 1; n <= classes.length; ++n) list.push(tag + classes.slice(0, n).map((c) => '.' + CSS.escape(c)).join(''));
    return list;
  };
  const place = (el) => {
    const same = [...el.parentElement.children].filter((kid) => kid.localName === el.localName);
    return CSS.escape(el.localName) + (same.length > 1 ? `:nth-of-type(${same.indexOf(el) + 1})` : '');
  };
  const selector = (el) => {
    for (const one of names(el)) if (only(one, el)) return one;
    // Inside the nearest thing that has a name of its own.
    let path = names(el).find((one) => el.parentElement && el.parentElement.querySelectorAll(':scope > ' + one).length === 1) || place(el);
    for (let up = el.parentElement, depth = 0; up && depth < 12; up = up.parentElement, ++depth) {
      if (isRoot(up)) return only('body > ' + path, el) ? 'body > ' + path : '';
      for (const one of names(up)) if (only(`${one} > ${path}`, el)) return `${one} > ${path}`;
      path = place(up) + ' > ' + path;
    }
    return only(path, el) ? path : '';
  };

  // -- Drawing ---------------------------------------------------------------
  const STYLE = `
    :host { all: initial !important; position: fixed !important; inset: 0 !important; z-index: 2147483647 !important; }
    .shield { position: absolute; inset: 0; cursor: crosshair; }
    .frame { position: absolute; left: 0; top: 0; box-sizing: border-box; border: 2px solid #F0B429; border-radius: 10px;
      background: rgba(255, 212, 92, .16); box-shadow: 0 0 0 1px rgba(0, 0, 0, .12); opacity: 0; pointer-events: none;
      transition: transform .2s cubic-bezier(.3, .9, .3, 1), width .2s cubic-bezier(.3, .9, .3, 1), height .2s cubic-bezier(.3, .9, .3, 1), opacity .12s; }
    .frame.on { opacity: 1; }
    .name { position: absolute; left: -2px; bottom: 100%; margin-bottom: 4px; max-width: 320px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .frame.low .name { bottom: auto; top: 4px; left: 4px; margin: 0; }
    .name, .tag { font: 600 11px/16px -apple-system, system-ui, sans-serif; color: #1B1A17; background: #FFD45C;
      border: 1px solid rgba(0, 0, 0, .18); border-radius: 5px; padding: 0 5px; }
    .tag { position: absolute; left: 0; top: 0; min-width: 8px; text-align: center; pointer-events: none; }
    @media (prefers-reduced-motion: reduce) { .frame { transition: none; } }`;
  const build = () => {
    host = document.createElement('div');
    const root = host.attachShadow({mode: 'closed'});
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(STYLE);
    root.adoptedStyleSheets = [sheet];
    shield = document.createElement('div'); shield.className = 'shield';
    frame = document.createElement('div'); frame.className = 'frame';
    name = document.createElement('div'); name.className = 'name';
    frame.append(name); root.append(shield, frame);
    shield.addEventListener('mousemove', (event) => { point = [event.clientX, event.clientY]; hover(); });
    document.documentElement.append(host);
    addEventListener('scroll', moved, {capture: true, passive: true});
    addEventListener('resize', moved);
    // Kept for Back, the page must not come back with it on.
    addEventListener('pagehide', stop, {once: true});
  };
  const draw = () => {
    if (!marked?.isConnected || !rect(marked).width) { marked = null; frame.classList.remove('on'); return; }
    const r = rect(marked), first = !frame.classList.contains('on');
    if (first) frame.style.transition = 'none';
    frame.style.transform = `translate(${r.left - 4}px, ${r.top - 4}px)`;
    frame.style.width = r.width + 8 + 'px'; frame.style.height = r.height + 8 + 'px';
    frame.classList.toggle('low', r.top < 30);
    name.textContent = label(marked);
    if (first) { frame.getBoundingClientRect(); frame.style.transition = ''; }
    frame.classList.add('on');
  };
  const letters = () => {
    for (const tag of tags) tag.node.remove();
    tags = blocks().map((el, i) => {
      const node = document.createElement('div'); node.className = 'tag'; node.textContent = keys[i].toUpperCase();
      frame.before(node);
      return {el, key: keys[i], node};
    });
    lay();
    if (!calm()) tags.forEach(({node}, i) => node.animate(
      [{opacity: 0, scale: .3}, {opacity: 1, scale: 1}], {duration: 160, delay: i * Math.min(28, 170 / tags.length), easing: 'cubic-bezier(.2, 1.4, .4, 1)', fill: 'backwards'}));
  };
  const lay = () => {
    const used = [];
    for (const {el, node} of tags) {
      const r = el.isConnected && seen(el);
      node.hidden = !r; node.style.display = r ? '' : 'none';
      if (!r) continue;
      let x = r.left + 6, y = r.top + 6;
      while (used.some(([a, b]) => Math.abs(a - x) < 20 && Math.abs(b - y) < 18)) x += 22;
      used.push([x, y]);
      node.style.transform = `translate(${x}px, ${y}px)`;
    }
  };
  const moved = () => {
    if (waiting) return;
    waiting = requestAnimationFrame(() => { waiting = 0; if (!host) return; lay(); draw(); });
  };
  const hover = () => {
    if (!host || !point) return;
    const el = blockAt(...point);
    if (!el || el === marked) return;
    // Inside what Bigger chose, small moves keep it.
    if (trail.length && marked?.contains(el)) return;
    trail = []; marked = el; draw();
  };
  const bigger = () => {
    if (!marked) return;
    let up = marked.parentElement;
    while (!isRoot(up) && sameBox(up, marked)) up = up.parentElement;
    if (isRoot(up)) return;
    trail.push(marked); marked = whole(up); draw();
  };
  const smaller = () => {
    if (!marked) return;
    const back = trail.pop();
    if (back?.isConnected) { marked = back; draw(); return; }
    let best = null, area = 0;
    for (const kid of marked.querySelectorAll('*')) {
      const r = seen(kid);
      if (!r || sameBox(kid, marked) || inline(kid)) continue;
      const inside = !point || point[0] >= r.left && point[0] <= r.left + r.width && point[1] >= r.top && point[1] <= r.top + r.height;
      if (inside && r.area > area) { best = kid; area = r.area; }
    }
    if (best) { marked = best; draw(); }
  };
  // What to hide, faded out first so it is seen to go.
  const choose = async (el) => {
    if (!el) return null;
    const found = selector(el);
    if (!found) return {error: 'Merlin can’t tell that part from the rest of the page. Try a bigger one.'};
    const result = {selector: found, label: label(el)};
    if (host) { frame.classList.remove('on'); for (const tag of tags) tag.node.style.display = 'none'; }
    if (!calm() && el.animate) {
      const fade = el.animate([{opacity: 1, transform: 'none', filter: 'blur(0)'}, {opacity: 0, transform: 'scale(.94)', filter: 'blur(5px)'}],
        {duration: 170, easing: 'ease-in', fill: 'forwards'});
      await Promise.race([fade.finished.catch(() => {}), new Promise((done) => setTimeout(done, 260))]);
      // The fade ends once the block is really hidden, so that Undo brings
      // back one that can be seen.
      const clear = (looks) => {
        if (looks > 0 && el.isConnected && getComputedStyle(el).display !== 'none') setTimeout(clear, 20, looks - 1);
        else fade.cancel();
      };
      clear(20);
    }
    return result;
  };
  // What is hidden changed. The page has the new list a moment after this is
  // told, so the letters are given out again once the blocks are others.
  const relabel = (looks) => {
    if (!host) return;
    const now = blocks();
    if (now.length !== tags.length || now.some((el, i) => el !== tags[i].el)) { letters(); hover(); return; }
    if (looks > 0) setTimeout(relabel, 40, looks - 1);
  };
  let choice = null;
  const pick = (el) => { choice = {done: false, value: null}; const mine = choice; choose(el).then((value) => { mine.done = true; mine.value = value; }); };
  const stop = () => {
    removeEventListener('scroll', moved, {capture: true}); removeEventListener('resize', moved);
    host?.remove(); host = null; tags = []; marked = null; trail = []; point = null;
  };
  return {
    start(letterKeys) { stop(); keys = letterKeys; build(); letters(); return tags.length; },
    again() { if (!host) return; marked = null; trail = []; draw(); relabel(25); },
    bigger, smaller, stop,
    click(x, y) { point = [x, y]; hover(); pick(marked); },
    marked() { pick(marked); },
    letter(key) { const tag = tags.find((t) => t.key === key && t.node.style.display !== 'none'); pick(tag?.el); },
    at(x, y) { pick(blockAt(x, y)); },
    choice() { return choice?.done ? {value: choice.value} : null; },
  };
})())
)JS";

}  // namespace modal_browser
