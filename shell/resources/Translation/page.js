// Reads a page's words for the translator and puts the translation in their
// place. It runs in a world of its own in the page, which the page's scripts
// can't see, and is asked for one thing at a time (merlin-shell's
// translate.rs). Every answer is JSON.
//
// The page keeps its own elements and text nodes: they are given new words
// and at most change places among their siblings, since scripts that still
// hold them would fail if they were gone.
(() => {
  if (globalThis.merlinTranslation) return;

  // Nothing inside them is read, and no sentence runs through them.
  const APART = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'TEXTAREA', 'PRE', 'IFRAME', 'OBJECT', 'EMBED', 'AUDIO',
    'VIDEO', 'CANVAS', 'MATH', 'INPUT', 'METER', 'PROGRESS']);
  // Kept as they are, in the middle of a sentence.
  const WHOLE = new Set(['BR', 'IMG', 'PICTURE', 'WBR', 'CODE', 'KBD', 'SAMP', 'VAR', 'svg']);
  const INLINE = new Set(['A', 'ABBR', 'ACRONYM', 'B', 'BDI', 'BDO', 'BIG', 'CITE', 'DATA', 'DEL', 'DFN', 'EM', 'FONT', 'I', 'INS',
    'LABEL', 'MARK', 'Q', 'RP', 'RT', 'RUBY', 'S', 'SMALL', 'SPAN', 'STRIKE', 'STRONG', 'SUB', 'SUP', 'TIME', 'TT', 'U']);
  const SPOKEN = ['title', 'alt', 'placeholder', 'aria-label'];
  const WORDS = /\p{L}{2}/u;
  const AHEAD = 1.5; // Screens translated before they are scrolled to.
  const BATCH = {units: 12, letters: 2400};

  let on = false, next = 1, done = 0;
  let queue = []; // Units still to translate, as the page has them.
  const waiting = new Map(); // Sent, by id.
  const kept = new Map(); // A text node or an element's attribute: {own, given}.
  const orders = new Map(); // An element: its children as they were.
  const added = new Set(); // What a translation needed more of.
  let owner = new WeakMap(); // A text node: the unit it is queued in.
  const observer = new MutationObserver((records) => follow(records));

  const off = (element) => element.isContentEditable || element.translate === false || element.classList?.contains('notranslate');
  const whole = (element) => WHOLE.has(element.tagName);
  function inline(node) {
    if (node.nodeType === Node.TEXT_NODE || node.nodeType === Node.COMMENT_NODE) return true;
    if (node.nodeType !== Node.ELEMENT_NODE) return false;
    if (whole(node)) return true;
    if (!INLINE.has(node.tagName) || node.shadowRoot) return false;
    const {display} = getComputedStyle(node);
    if (!display.startsWith('inline') && display !== 'contents' && !display.startsWith('ruby')) return false;
    return [...node.childNodes].every(inline);
  }

  const texts = (nodes) => nodes.flatMap((node) => {
    if (node.nodeType === Node.TEXT_NODE) return [node];
    return node.nodeType !== Node.ELEMENT_NODE || whole(node) || off(node) ? [] : texts([...node.childNodes]);
  });
  const given = (text) => kept.get(text)?.given === text.nodeValue;

  // A run of words and the inline elements among them, unless it is
  // translated already.
  function run(parent, nodes) {
    const words = texts(nodes);
    if (!words.some((text) => WORDS.test(text.nodeValue))) return;
    const fresh = words.filter((text) => !given(text));
    if (!fresh.length) return;
    if (fresh.length < words.length) {
      // The page changed some words of a run that was translated.
      for (const text of fresh) if (WORDS.test(text.nodeValue)) add({parent: text.parentNode, nodes: [text]}, [text]);
    } else {
      add({parent, nodes}, words);
    }
  }
  function add(unit, words) {
    for (const text of words) {
      const before = owner.get(text);
      if (before) before.gone = true;
      owner.set(text, unit);
    }
    queue.push(unit);
  }

  function collect(element) {
    if (off(element)) return;
    for (const name of SPOKEN) attribute(element, name);
    if (APART.has(element.tagName) || whole(element)) return;
    // Without a value of its own, an option sends its words.
    if (element.tagName === 'OPTION' && !element.hasAttribute('value')) return;
    if (element.shadowRoot) children(element.shadowRoot);
    children(element);
  }
  function children(parent) {
    let nodes = [];
    const end = () => { if (nodes.length) run(parent, nodes); nodes = []; };
    for (const node of parent.childNodes) {
      if (inline(node)) {
        nodes.push(node);
        if (node.nodeType === Node.ELEMENT_NODE && !whole(node)) named(node);
      } else {
        end();
        if (node.nodeType === Node.ELEMENT_NODE) collect(node);
      }
    }
    end();
  }
  function named(element) {
    for (const each of [element, ...element.querySelectorAll('*')]) for (const name of SPOKEN) attribute(each, name);
  }
  function attribute(element, name) {
    const value = element.getAttribute(name);
    if (!value || !WORDS.test(value) || kept.get(element)?.[name]?.given === value) return;
    if (!queue.some((unit) => unit.parent === element && unit.name === name)) queue.push({parent: element, name});
  }

  // Words to markup: elements are numbered spans, whole ones numbered images,
  // and a line break that shows is an image too.
  const LINE = '<img id="line">';
  const escape = (text) => text.replace(/\s+/g, ' ').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const breaks = (text) => /\S\s*\n|\n\s*\S/.test(text.nodeValue) && text.parentElement &&
    getComputedStyle(text.parentElement).whiteSpace.match(/^(pre|break)/);
  function markup(unit) {
    unit.source = source(unit);
    if (unit.name) return escape(unit.source.trim());
    unit.elements = [];
    const write = (node) => {
      if (node.nodeType === Node.TEXT_NODE) {
        return breaks(node) ? node.nodeValue.split('\n').map(escape).join(LINE) : escape(node.nodeValue);
      }
      if (node.nodeType !== Node.ELEMENT_NODE) return '';
      const id = unit.elements.push(node) - 1;
      if (whole(node) || off(node) || !node.childNodes.length) return `<img id="${id}">`;
      return `<span id="${id}">${[...node.childNodes].map(write).join('')}</span>`;
    };
    return unit.nodes.map(write).join('').trim();
  }

  const source = ({parent, name, nodes}) =>
    name ? parent.getAttribute(name) ?? '' : texts(nodes).map((text) => text.nodeValue).join('\u0000');

  const NAMED = {amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: '\u00a0'};
  const unescape = (text) => text.replace(/&(#x?[\da-f]+|\w+);/gi, (all, name) => {
    if (name[0] !== '#') return NAMED[name] ?? all;
    const code = parseInt(name[1] === 'x' ? name.slice(2) : name.slice(1), name[1] === 'x' ? 16 : 10);
    return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : '';
  });
  // The markup as a tree of strings and {id, inside}. Only what `markup`
  // writes means anything; nothing of it is ever given to the page as HTML.
  function tree(html) {
    const top = {inside: []}, open = [top];
    const say = ({inside}, words) => {
      if (typeof inside[inside.length - 1] === 'string') inside[inside.length - 1] += words;
      else inside.push(words);
    };
    for (const [, close, tag, rest, words] of html.matchAll(/<(\/?)(\w+)([^>]*)>|([^<]+)/g)) {
      const at = open[open.length - 1];
      if (words !== undefined) say(at, unescape(words));
      else if (rest.includes('id="line"')) say(at, '\n');
      else if (close) { if (open.length > 1) open.pop(); }
      else {
        const made = {id: Number(/id="?(\d+)/.exec(rest)?.[1] ?? -1), inside: []};
        at.inside.push(made);
        if (tag !== 'img') open.push(made);
      }
    }
    return top.inside;
  }

  function word(text, value) {
    // Its own words are the page's latest, which may be newer than those kept.
    const own = given(text) ? kept.get(text).own : text.nodeValue;
    if (text.nodeValue !== value) text.nodeValue = value;
    kept.set(text, {own, given: value});
  }

  // Gives `nodes`, which lie side by side in `parent`, the words and order
  // of `parts`.
  function fill(parent, nodes, parts, elements, used) {
    if (!nodes.length && !parts.length) return;
    if (!orders.has(parent)) orders.set(parent, [...parent.childNodes]);
    const spare = nodes.filter((node) => node.nodeType === Node.TEXT_NODE);
    const mine = new Set(nodes), wanted = [], end = nodes.length ? nodes[nodes.length - 1].nextSibling : null;
    const say = (value) => {
      let text = spare.shift();
      if (!text) { text = document.createTextNode(''); added.add(text); }
      word(text, value);
      wanted.push(text);
    };
    for (const part of parts) {
      if (typeof part === 'string') { say(part); continue; }
      let element = elements[part.id];
      if (!element || (!mine.has(element) && !used.has(element))) {
        // Something that belongs elsewhere: keep only its words.
        const words = (function flat(inside) { return inside.map((p) => typeof p === 'string' ? p : flat(p.inside)).join(''); })(part.inside);
        if (words) say(words);
        continue;
      }
      if (used.has(element)) {
        // The translation parts what was one: another one like it.
        if (whole(element) || !part.inside.length) continue;
        element = element.cloneNode(false);
        element.removeAttribute('id');
        added.add(element);
        fill(element, [], part.inside, elements, used);
      } else {
        used.add(element);
        if (!whole(element) && !off(element)) fill(element, [...element.childNodes], part.inside, elements, used);
      }
      wanted.push(element);
    }
    for (const text of spare) word(text, '');
    // What the translation has no place for keeps the one it had.
    nodes.forEach((node, index) => {
      if (!wanted.includes(node)) wanted.splice(index ? wanted.indexOf(nodes[index - 1]) + 1 : 0, 0, node);
    });
    place(parent, wanted, nodes[0] ?? null, end);
  }

  // Puts `wanted` in order from `at` on, moving only what has to.
  function place(parent, wanted, at, end) {
    for (const node of wanted) {
      if (node === at) at = at.nextSibling;
      else parent.insertBefore(node, at ?? end);
    }
  }

  function put(unit, html) {
    const {parent, name, nodes} = unit;
    if (unit.gone) return;
    // The page may have changed it while it was away.
    if (source(unit) !== unit.source) return name ? attribute(parent, name) : parent.isConnected && children(parent);
    if (name) {
      const names = kept.get(parent) ?? {}, now = parent.getAttribute(name), value = unescape(html);
      names[name] = {own: names[name]?.given === now ? names[name].own : now, given: value};
      kept.set(parent, names);
      parent.setAttribute(name, value);
      return;
    }
    if (!nodes.every((node) => node.parentNode === parent) || nodes.some((node, i) => i && node.previousSibling !== nodes[i - 1])) {
      if (parent.isConnected) children(parent);
      return;
    }
    const parts = tree(html);
    const words = texts(nodes), [first, last] = [words[0].nodeValue, words[words.length - 1].nodeValue];
    if (/^\s/.test(first)) typeof parts[0] === 'string' ? parts[0] = ` ${parts[0].trimStart()}` : parts.unshift(' ');
    const at = parts.length - 1;
    if (/\s$/.test(last)) typeof parts[at] === 'string' ? parts[at] = `${parts[at].trimEnd()} ` : parts.push(' ');
    fill(parent, nodes, parts, unit.elements, new Set());
    if (parent.animate && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
      parent.animate([{opacity: 0.35}, {opacity: 1}], {duration: 180, easing: 'ease-out'});
    }
  }

  function follow(records) {
    const again = new Set();
    for (const {type, target, addedNodes, attributeName} of records) {
      if (type === 'attributes') attribute(target, attributeName);
      else if (type === 'characterData') { if (!given(target) && target.parentNode) again.add(target.parentNode); }
      else for (const node of addedNodes) {
        if (added.has(node) || !node.isConnected) continue;
        if (node.nodeType === Node.ELEMENT_NODE && !inline(node)) collect(node);
        else if (node.nodeType === Node.TEXT_NODE ? !given(node) : node.nodeType === Node.ELEMENT_NODE) again.add(target);
      }
    }
    for (let parent of again) {
      while (parent.parentElement && INLINE.has(parent.tagName) && inline(parent)) parent = parent.parentElement;
      if (parent.isConnected && !(parent.closest?.('[translate=no],.notranslate'))) children(parent);
    }
  }

  const WATCH = {subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: SPOKEN};
  // Changes the page without taking it for the page's own doing.
  function quietly(change) {
    follow(observer.takeRecords());
    try { change(); } finally { observer.takeRecords(); }
  }

  function near({parent, nodes}, height) {
    if (parent.tagName === 'TITLE') return 0;
    let box = (parent instanceof ShadowRoot ? parent.host : parent.closest('select') ?? parent).getBoundingClientRect();
    if (!box.width && !box.height && nodes) {
      // An element without a box of its own can have words that show.
      const range = document.createRange();
      range.setStartBefore(nodes[0]);
      range.setEndAfter(nodes[nodes.length - 1]);
      box = range.getBoundingClientRect();
    }
    if (!box.width && !box.height) return -1;
    if (box.bottom < -AHEAD * height || box.top > (1 + AHEAD) * height) return -1;
    return box.bottom >= 0 && box.top <= height ? 0 : 1;
  }

  // The next words to translate, what is on the screen first, and how much
  // is left near it and beyond.
  function take() {
    queue = queue.filter((unit) => !unit.gone && unit.parent.isConnected);
    const height = innerHeight, close = [[], []], chosen = [];
    for (const unit of queue) close[near(unit, height)]?.push(unit);
    const ready = close.flat();
    let letters = 0;
    for (const unit of ready) {
      const html = markup(unit);
      if (chosen.length && letters + html.length > BATCH.letters) break;
      letters += html.length;
      const id = next++;
      waiting.set(id, unit);
      chosen.push([id, html]);
      if (chosen.length === BATCH.units) break;
    }
    const sent = new Set(chosen.map(([id]) => waiting.get(id)));
    queue = queue.filter((unit) => !sent.has(unit));
    return {units: chosen, done, near: ready.length, far: queue.length - (ready.length - chosen.length)};
  }

  // What the page is written in, as it says and as it reads.
  function look() {
    let words = '';
    const walker = document.createTreeWalker(document.body ?? document, NodeFilter.SHOW_TEXT);
    for (let seen = 0, text; seen < 4000 && words.length < 2000 && (text = walker.nextNode()); seen++) {
      const parent = text.parentElement;
      if (!parent || !WORDS.test(text.nodeValue) || parent.closest('script,style,noscript,template,textarea,pre,code,svg')) continue;
      if (parent.checkVisibility?.() === false) continue;
      words += `${text.nodeValue.trim().replace(/\s+/g, ' ')}\n`;
    }
    const own = document.querySelector('meta[name="google" i][content="notranslate" i],meta[name="google" i][value="notranslate" i]');
    return {url: location.href, says: document.documentElement.lang ?? '', words, refuses: !!own || document.documentElement.translate === false, on};
  }

  const acts = {
    look,
    start() {
      if (!on) {
        on = true;
        done = 0;
        const title = document.querySelector('head > title');
        if (title) children(title);
        if (document.body) collect(document.body);
        observer.observe(document.documentElement, WATCH);
      }
      // What was sent before the tab was left never came back.
      queue.unshift(...waiting.values());
      waiting.clear();
      return take();
    },
    // Puts in what was translated, and takes the next.
    next(translated) {
      if (!on) return {off: true};
      quietly(() => {
        for (const [id, html] of translated ?? []) {
          const unit = waiting.get(id);
          waiting.delete(id);
          if (unit && html !== null) put(unit, html);
          done++;
        }
      });
      return take();
    },
    // The page as it was.
    stop() {
      if (!on) return {off: true};
      follow(observer.takeRecords());
      observer.disconnect();
      on = false;
      for (const [parent, before] of orders) {
        if (!before.every((node) => node.parentNode === parent)) continue;
        const mine = new Set(before), now = [...parent.childNodes].filter((node) => mine.has(node));
        if (now.some((node, index) => node !== before[index])) place(parent, before, parent.firstChild, null);
      }
      for (const node of added) node.remove();
      for (const [node, value] of kept) {
        if (node.nodeType === Node.TEXT_NODE) { if (node.nodeValue === value.given) node.nodeValue = value.own; continue; }
        for (const [name, {own, given}] of Object.entries(value)) if (node.getAttribute(name) === given) node.setAttribute(name, own);
      }
      queue = [];
      owner = new WeakMap();
      for (const map of [waiting, kept, orders, added]) map.clear();
      return {off: true};
    },
  };
  globalThis.merlinTranslation = (act, given) => {
    try {
      return JSON.stringify(acts[act](given));
    } catch (error) {
      return JSON.stringify({error: String(error?.stack ?? error)});
    }
  };
})();
