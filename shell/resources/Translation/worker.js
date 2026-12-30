// Translates on this Mac with Mozilla's Bergamot and its models, both under
// the Mozilla Public License 2.0 (NOTICE). It is asked for one thing at a
// time: {id, load: {pair, files}} reads a model, {id, chain, texts} translates
// marked up text through one model, or through English with two.
importScripts('bergamot-translator.js');

// How each file must lie in memory.
const ALIGNMENT = {model: 256, lex: 64, vocab: 64, srcvocab: 64, trgvocab: 64};
// As Firefox sets it: a quick search, in whole numbers.
const CONFIG = {
  'beam-size': 1, 'normalize': '1.0', 'word-penalty': 0, 'max-length-break': 128, 'mini-batch-words': 1024,
  'workspace': 128, 'max-length-factor': '2.0', 'skip-cost': true, 'cpu-threads': 0, 'quiet': true,
  'quiet-translation': true, 'gemm-precision': 'int8shiftAlphaAll', 'alignment': 'soft',
};
const MEMORY = 40 * 1024 * 1024;

const read = async (url) => {
  const answer = await fetch(url);
  if (!answer.ok) throw new Error(`${url} is missing`);
  return answer.arrayBuffer();
};

const engine = (async () => {
  const wasmBinary = await read('bergamot-translator.wasm');
  const module = await new Promise((ready, fail) => {
    const made = loadBergamot({
      INITIAL_MEMORY: MEMORY, wasmBinary, print() {}, printErr() {},
      onAbort: () => fail(new Error('The translator stopped')),
      // The module is a thenable of its own: hand it over in a box.
      onRuntimeInitialized: () => Promise.resolve().then(() => ready({made})),
    });
  });
  return {bergamot: module.made, service: new module.made.BlockingService({cacheSize: 0})};
})();

const models = new Map();

async function load({pair, files}) {
  const {bergamot} = await engine;
  if (models.has(pair)) return;
  const held = {};
  for (const [kind, url] of Object.entries(files)) {
    const bytes = new Uint8Array(await read(url));
    held[kind] = new bergamot.AlignedMemory(bytes.byteLength, ALIGNMENT[kind]);
    held[kind].getByteArrayView().set(bytes);
  }
  const words = new bergamot.AlignedMemoryList();
  for (const kind of ['vocab', 'srcvocab', 'trgvocab']) if (held[kind]) words.push_back(held[kind]);
  const config = Object.entries(CONFIG).map(([key, value]) => `${key}: ${value}`).join('\n');
  const [from, to] = pair.split('>');
  models.set(pair, new bergamot.TranslationModel(from, to, config, held.model, held.lex, words, null));
}

async function translate({chain, texts}) {
  const {bergamot, service} = await engine;
  const asked = new bergamot.VectorString(), options = new bergamot.VectorResponseOptions();
  let answers;
  try {
    for (const text of texts) {
      asked.push_back(text);
      options.push_back({qualityScores: false, alignment: true, html: true});
    }
    const [first, second] = chain.map((pair) => models.get(pair));
    answers = second ? service.translateViaPivoting(first, second, asked, options) : service.translate(first, asked, options);
    return texts.map((_, index) => answers.get(index).getTranslatedText());
  } finally {
    for (const held of [asked, options, answers]) held?.delete();
  }
}

let last = Promise.resolve();
onmessage = ({data}) => {
  last = last.then(async () => {
    try {
      postMessage({id: data.id, texts: data.load ? await load(data.load) ?? [] : await translate(data)});
    } catch (error) {
      postMessage({id: data.id, error: String(error?.message ?? error)});
    }
  });
};
