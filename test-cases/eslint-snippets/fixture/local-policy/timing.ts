import { loom as spin } from "weaving";
const local = () => 0;
let selected = local;
async function after() {
  await Promise.resolve();
  return selected;
}
async function before() {
  const saved = selected;
  await Promise.resolve();
  return saved;
}
const early = before();
const pending = after();
selected = spin;
(await pending)();
(await early)();

let current = local;
function get() { return current; }
for (const _item of [1, 2]) {
  get()();
  current = spin;
}
let fallback = () => 0;
let alternate = () => 0;
for (const _item of [1, 2]) {
  fallback ??= spin;
  fallback();
  fallback = null;
  alternate ||= spin;
  alternate();
  alternate = false;
}
let once = local;
for (const _item of [1]) {
  once();
  once = spin;
}
let stopped = local;
for (const _item of [1, 2]) {
  stopped();
  stopped = spin;
  break;
}
function _leave() {
  let chosen = local;
  for (const _item of [1, 2]) {
    chosen();
    chosen = spin;
    return;
  }
}
let cleared = local;
for (const _item of [1, 2]) {
  cleared();
  cleared = spin;
  cleared = local;
}

let resumed = local;
async function replaceAfterPause() {
  await 0;
  resumed = spin;
  return resumed;
}
const replacement = replaceAfterPause();
resumed = local;
(await replacement)();

let uncertain = local;
async function maybePause() {
  if (pause) await 0;
  return uncertain;
}
const unknown = maybePause();
uncertain = spin;
(await unknown)();

let first = local;
let second = local;
for (const _item of [1, 2]) {
  first();
  first = second;
  second = spin;
}
let third = local;
let fourth = local;
for (const _item of [1, 2, 3]) {
  third();
  third = fourth;
  fourth = spin;
}
for (let next of [local, local]) {
  next();
  next = spin;
}
let assigned;
for (assigned of [local, local]) {
  assigned();
  assigned = spin;
}
for (let [entry] of [[local], [local]]) {
  entry();
  entry = spin;
}
let restored = local;
async function readRestored() {
  await Promise.resolve();
  return restored;
}
{
  const task = readRestored();
  restored = spin;
  restored = local;
  (await task)();
}

let read = () => local;
let captured = local;
for (const _item of [1, 2]) {
  read()();
  read = () => captured;
  captured = spin;
}
let copied = local;
let source = local;
for (const _item of [1, 2]) {
  copied();
  copied = (() => source)();
  source = spin;
}
let outer = local;
for (const _item of [1, 2]) {
  (() => {
    for (const _inner of [1]) {
      outer();
    }
  })();
  outer = spin;
}
let spread = local;
let intermediate = local;
for (const _item of [1, 2, ...[3]]) {
  spread();
  spread = intermediate;
  intermediate = spin;
}

let snapshot = () => local;
let original = local;
for (const _item of [1, 2]) {
  const saved = original;
  snapshot()();
  snapshot = () => saved;
  original = spin;
}
let reset = local;
for (const _item of [1, 2]) {
  (() => {
    for (reset of [local]) {
      reset();
      reset = spin;
    }
  })();
}
let cleaned = local;
let input = local;
for (const _item of [1, 2]) {
  cleaned();
  (() => {
    try { cleaned = null; } finally { cleaned ??= input; }
  })();
  input = spin;
}

let snapSource = local;
for (const _item of [1, 2]) {
  const saved = snapSource;
  (() => {
    for (snapSource of [local]) {
      (() => saved)()();
      snapSource();
    }
  })();
  snapSource = spin;
}
let readLate = () => local;
let readCleared = () => local;
let late = local;
for (const _item of [1, 2]) {
  let saved = late;
  let cleared = local;
  readLate()();
  readCleared()();
  readLate = () => saved;
  readCleared = () => cleared;
  saved = late = spin;
  cleared = spin;
  cleared = local;
}

let earlier = local;
for (const _item of [1, 2]) {
  let saved = local;
  const currentRead = () => saved;
  earlier();
  earlier = currentRead();
  saved = spin;
}

let replace = () => local;
let discard = () => local;
for (const _item of [1, 2]) {
  replace()();
  discard()();
  let saved = local;
  let restricted = spin;
  replace = () => { saved = spin; return saved; };
  discard = () => { restricted = local; return restricted; };
}
let assignShared = () => local;
let shared = local;
for (const _item of [1, 2]) {
  assignShared()();
  let saved = local;
  assignShared = () => { saved = shared; return saved; };
  shared = spin;
}

const alias = local;
let coalesce = () => local;
let or = () => local;
let empty = () => local;
let changed = () => local;
let resetCapture = () => local;
let unknownCapture = () => local;
for (const item of [1, 2]) {
  coalesce()();
  or()();
  empty()();
  changed()();
  resetCapture()();
  unknownCapture()();
  let first = alias;
  let second = alias;
  let third = null;
  let mutable = local;
  mutable = null;
  let fourth = mutable;
  let fifth = alias;
  let sixth = choose(item);
  coalesce = () => { first ??= spin; return first; };
  or = () => { second ||= spin; return second; };
  empty = () => { third ??= spin; return third; };
  changed = () => { fourth ||= spin; return fourth; };
  resetCapture = () => { fifth = null; fifth ??= spin; return fifth; };
  unknownCapture = () => { sixth ||= spin; return sixth; };
}

function localDeclaration() {}
let keepDeclared = () => local;
let clearIndirectly = () => local;
for (const _item of [1, 2]) {
  keepDeclared()();
  clearIndirectly()();
  let declared = localDeclaration;
  let captured = local;
  const clearSaved = () => { captured = null; };
  keepDeclared = () => { declared ||= spin; return declared; };
  clearIndirectly = () => { clearSaved(); local(); captured ??= spin; return captured; };
}
