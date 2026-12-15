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
