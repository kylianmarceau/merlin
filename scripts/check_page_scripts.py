#!/usr/bin/env python3
"""Syntax-checks the JavaScript in page_scripts.cc with Node, exactly as the
C++ assembles it (helpers + template + arguments). Skips if node is absent.

The scripts only run inside Chromium, so without this a typo shows up as a
silent no-op in browser tests."""
import re, shutil, subprocess, sys, tempfile, pathlib

SRC = pathlib.Path(__file__).resolve().parent.parent / \
    "overlay/chrome/browser/ui/modal_browser/page_scripts.cc"

if not shutil.which("node"):
    print("node not found; skipping page script check")
    sys.exit(0)

src = SRC.read_text()

def raw(name):
    # C++ raw string R"JS(...)JS": the content ends before the ')JS"'.
    m = re.search(r'constexpr char ' + name + r'\[\] = R"JS\((.*?)\)JS";', src, re.S)
    if not m:
        sys.exit(f"{name} not found in {SRC}")
    return m.group(1)

helpers = raw("kHelpers")

def scoped(template, args, helpers=helpers):
    # Mirrors Scoped() in page_scripts.cc.
    return ("(() => {" + helpers + "\nconst __mbRun = " + template +
            ";\nreturn __mbRun(" + args + ");\n})()")

collect = scoped(raw("kCollect"), "2")
activation = scoped(raw("kActivationTemplate"), "1, 3")
scroll_helpers = raw("kScrollHelpers")
scroll = scoped(raw("kScrollTemplate"), "'half-down', 2, 60, true", scroll_helpers)
document = scoped(raw("kDocument"), "")
reveal = scoped(raw("kRevealTemplate"), "4")
jump = scoped(raw("kJumpTemplate"), "'code', false, 2")
extend = scoped(raw("kExtendSelectionTemplate"), "true, 'word', 3")
clear = scoped(raw("kClearSelection"), "")
selection = scoped(raw("kSelectionText"), "")
mark = scoped(raw("kMarkPosition"), "")
scroll_to = scoped(raw("kScrollToTemplate"), "0, 1200", scroll_helpers)
field_info = scoped(raw("kFieldInfoTemplate"), "'123'")
field_value = scoped(raw("kFieldValueTemplate"), "'123'")
# The C++ passes the text as a JSON string literal.
field_write = scoped(raw("kFieldWriteTemplate"), "'123', \"a \\\"quoted\\\" line\\n\"")
cases = {
    "collect": collect,
    "activation": activation,
    "scroll": scroll,
    "document": document,
    "reveal": reveal,
    "jump": jump,
    "extend selection": extend,
    "clear selection": clear,
    "selection text": selection,
    "mark position": mark,
    "scroll to": scroll_to,
    "field info": field_info,
    "field value": field_value,
    "field write": field_write,
    # Isolated worlds keep globals between runs: running the scripts one
    # after another in one scope must not redeclare anything.
    "every script in one scope": ";\n".join(
        [collect, activation, scroll, document, reveal, jump, extend, clear,
         selection, mark, scroll_to, field_info, field_value, field_write,
         collect]),
}
# Exercise the field boundary with minimal DOM stand-ins. These checks model
# metadata changing between browser approval and the eventual read/write.
field_safety = r"""
const assert = require('node:assert/strict');
global.window = {};
global.document = {body: {}};
global.HTMLInputElement = function() {};
global.HTMLTextAreaElement = function() {};
Object.defineProperty(HTMLInputElement.prototype, 'value', {
  set(value) { this.value = value; }
});
global.InputEvent = function() {};
global.Event = function() {};
let active;
const __mbDeepActive = () => active;
const __mbEditable = () => true;
function field() {
  return {type: 'text', tagName: 'INPUT', isConnected: true, value: 'draft',
          autocomplete: '', getAttribute(name) { return this[name] || ''; },
          dispatchEvent() {}};
}
"""
field_safety += "const inspect = " + raw("kFieldInfoTemplate") + ";\n"
field_safety += "const read = " + raw("kFieldValueTemplate") + ";\n"
field_safety += "const write = " + raw("kFieldWriteTemplate") + ";\n"
field_safety += r"""
active = field(); inspect('one');
assert.equal(read('one'), 'draft');
assert.equal(write('one', 'edited'), true);
assert.equal(active.value, 'edited');
assert.equal(read('stale'), null);
assert.equal(write('stale', 'wrong'), false);
for (const change of [e => e.type = 'password',
                       e => e.autocomplete = 'section-login ONE-TIME-CODE',
                       e => e.autocomplete = 'cc-number',
                       e => e.readOnly = true,
                       e => e.disabled = true]) {
  active = field(); inspect('two'); change(active);
  assert.equal(read('two'), null);
  assert.notEqual(write('two', 'secret'), true);
  assert.equal(active.value, 'draft');
}
active = field(); inspect('old');
active = field(); inspect('new');
assert.equal(write('old', 'stale save'), false);
assert.equal(active.value, 'draft');
"""

# A collection outlives its invocation. A pending activation must find the
# original element while attached, and tolerate removal or collection.
page_handles = r"""
const assert = require('node:assert/strict');
global.window = global;
global.location = {href: 'https://example.test/'};
global.document = {querySelector: () => document.body};
let jumps = 0;
const heading = {
  nodeType: 1, tagName: 'H1', isConnected: true,
  childNodes: [{nodeType: 3, nodeValue: 'Heading'}],
  getAttribute() { return null; }, matches() { return false; },
  getBoundingClientRect() { return {top: 100}; },
  scrollIntoView() { ++jumps; }
};
document.body = {childNodes: [heading]};
const __mbKids = el => el.childNodes;
const __mbDeepAll = () => [heading];
const __mbVisibleRect = el => ({left: 0, top: 0, width: 20, height: 10});
const __mbReachable = () => true;
const __mbEditable = () => false;
const __mbViewport = () => {}, __mbFrameOffset = () => {}, __mbFlash = () => {};
"""
for name, template in [('hints', 'kCollect'), ('activate', 'kActivationTemplate'),
                       ('outline', 'kDocument'), ('show', 'kRevealTemplate'),
                       ('move', 'kJumpTemplate')]:
    page_handles += "const " + name + " = " + raw(template) + ";\n"
page_handles += r"""
assert.equal(hints(0).t.length, 1);
assert.equal(outline().b.length, 1);
assert.ok(window.__modalBrowserHints[0] instanceof WeakRef);
assert.ok(window.__modalBrowserBlocks[0] instanceof WeakRef);
assert.equal(activate(0, 0).x, 10);
assert.equal(show(0), true);
assert.equal(move('heading', true, 1), true);
assert.equal(move('heading', true, 1), false);
assert.equal(jumps, 2);
heading.isConnected = false;
assert.equal(activate(0, 0), null);
assert.equal(show(0), false);
// Simulate a cleared weak handle without depending on GC scheduling.
window.__modalBrowserHints[0] = window.__modalBrowserBlocks[0] = {deref() {}};
assert.equal(activate(0, 0), null);
assert.equal(show(0), false);
assert.equal(activate(1, 0), null);
assert.equal(show(1), false);
"""

scroll_targets = r"""
const assert = require('node:assert/strict');
let visited = 0, scrolled;
function panel(size) {
  return {
    nodeType: 1, scrollHeight: 200, clientHeight: 100,
    getBoundingClientRect: () => ({top: 0, left: 0, bottom: size, right: size}),
    scrollBy({top}) { scrolled = [size, top]; }
  };
}
global.innerWidth = global.innerHeight = 100;
global.NodeFilter = {SHOW_ELEMENT: 1};
global.getComputedStyle = () => ({overflowY: 'auto'});
const root = panel(100);
root.scrollHeight = root.clientHeight;
const body = {}, small = panel(20), large = panel(60), last = panel(90);
global.document = {
  body, scrollingElement: root, elementFromPoint: () => null,
  querySelector: name => name === 'body' ? body : null,
  createTreeWalker(element) {
    assert.equal(element, body);
    return {nextNode() {
      ++visited;
      return visited < 3000 ? small : visited === 3000 ? large : last;
    }};
  }
};
"""
scroll_targets += "const scroll = " + raw("kScrollTemplate") + ";\n"
scroll_targets += r"""
scroll('down', 2, 60, false);
assert.equal(visited, 3000);
assert.deepEqual(scrolled, [60, 120]);
document.activeElement = small;
scroll('up', 1, 60, false);
assert.deepEqual(scrolled, [20, -60]);
assert.equal(visited, 3000);
"""

# The ad blocker's cosmetic script is delivered by the native isolated-world agent.
cosmetics = SRC.parents[3] / "renderer/merlin_adblock/cosmetics.js"
cases["native cosmetics"] = cosmetics.read_text().replace("MERLIN_PROCEDURAL_RULES", "[]").replace("MERLIN_COLLECT_IDENTIFIERS", "true")

cosmetic_fixture = r"""
const assert = require('node:assert/strict');
const events = {}, idle = [], ids = [], scans = [];
let notify, visits = 0;
global.performance = {now: () => 0};
global.requestIdleCallback = cb => idle.push(cb);
global.addEventListener = (name, cb) => events[name] = cb;
global.MutationObserver = class {
  constructor(cb) { notify = cb; }
  observe() {}
  disconnect() {}
};
global.__merlinAdblockReport = data => ids.push(...JSON.parse(data).ids);
global.NodeFilter = {SHOW_ELEMENT: 1};
global.location = {pathname: '/start', search: ''};
global.document = {
  nodeType: 9, children: [],
  createNodeIterator(root) {
    scans.push(root);
    const stack = [root];
    return {nextNode() {
      while (stack.length) {
        const element = stack.pop();
        for (let i = element.children.length; i--;) stack.push(element.children[i]);
        if (element.nodeType === 1) return element;
      }
      return null;
    }};
  }
};
function add(parentNode, id = '') {
  const element = {
    id, parentNode, nodeType: 1, children: [], classList: [], isConnected: true,
    matches(selector) { ++visits; return selector === '.ad' && this.ad; },
    hasAttribute(name) { return name === 'ad' && this.ad; },
    removeAttribute() { this.ad = false; }
  };
  parentNode.children.push(element);
  return element;
}
function insert(target, ...addedNodes) { return {type: 'childList', target, addedNodes}; }
function flush() {
  let slices = 0;
  while (idle.length) {
    assert.ok(++slices < 100);
    idle.shift()();
  }
}
const body = add(document);
"""
procedural = """[{selector:[{type:'css-selector', arg:'.ad'},
                            {type:'matches-path', arg:'/feed/'}],
                  action:{type:'remove-attr', arg:'ad'}}]"""
cosmetic_scans = cosmetic_fixture + cosmetics.read_text().replace(
    "MERLIN_PROCEDURAL_RULES", procedural).replace("MERLIN_COLLECT_IDENTIFIERS", "true")
cosmetic_scans += r"""
flush();
events.pageshow();
flush();
assert.equal(visits, 1);
const feed = add(body), card = add(feed), label = add(card, 'label');
label.ad = true;
notify([insert(card, label), insert(body, feed), insert(feed, card), insert(body, feed)]);
flush();
assert.equal(visits, 5);
assert.deepEqual(ids, ['label']);
assert.equal(label.ad, true);
location.pathname = '/feed';
__merlinAdblockRescan();
flush();
assert.equal(label.ad, false);
const burst = Array.from({length: 10000}, () => add(feed));
visits = 0;
notify(burst.map(row => insert(feed, row)));
idle.shift()();
assert.ok(visits > 0 && visits < burst.length);
burst[0].ad = true;
notify([{type: 'attributes', target: burst[0]}]);
flush();
assert.equal(visits, 10004); // feed + card + label + burst + one revisit
assert.equal(burst[0].ad, false);
events.pagehide();
label.ad = true;
events.pageshow();
flush();
assert.equal(label.ad, false);
assert.deepEqual(ids, ['label']);
"""
cosmetic_ids = cosmetic_fixture + cases["native cosmetics"] + r"""
flush();
const item = add(body, 'item'), nested = add(item, 'nested');
notify([insert(body, item), insert(item, nested)]);
flush();
__merlinAdblockRescan();
flush();
assert.deepEqual(ids, ['item', 'nested']);
assert.equal(scans.length, 2);
const burst = Array.from({length: 513}, (_, i) => add(body, String(i)));
notify([insert(body, ...burst)]);
flush();
assert.equal(ids.length, 514);
__merlinAdblockRescan();
flush();
assert.equal(ids.length, 515);
"""

failed = False
with tempfile.TemporaryDirectory() as d:
    for name, js in cases.items():
        path = pathlib.Path(d) / f"{name}.js"
        path.write_text(js)
        r = subprocess.run(["node", "--check", str(path)], capture_output=True, text=True)
        if r.returncode == 0:
            # Run it too, without a DOM: declaration errors surface at run
            # time, and a ReferenceError on `document` means we got past them.
            run = subprocess.run(["node", str(path)], capture_output=True, text=True)
            if "already been declared" in run.stderr or "SyntaxError" in run.stderr:
                r = run
        if r.returncode:
            failed = True
            print(f"{name}: syntax error\n{r.stderr}")
        else:
            print(f"{name}: ok")
for name, js in [("field safety", field_safety), ("page handles", page_handles),
                 ("scroll targets", scroll_targets), ("cosmetic scans", cosmetic_scans),
                 ("cosmetic identifiers", cosmetic_ids)]:
    r = subprocess.run(["node", "-e", js], capture_output=True, text=True)
    if r.returncode:
        failed = True
        print(f"{name}: FAILED\n" + r.stderr)
    else:
        print(f"{name}: ok")
sys.exit(1 if failed else 0)
