import { loom as spin } from "weaving";
let tools = { run: spin };
function clear() { tools = null; }
const reset = (() => { try { return () => { tools = { run: local }; }; } finally { clear(); tools ??= { run: local }; } })();
tools.run();

let kit = { run: spin };
const resetKit = (() => { try { return () => { kit = { run: local }; }; } finally { kit.run = local; kit ??= { run: local }; } })();
kit.run();

let fresh = { run: local };
function empty() { fresh = null; }
const resetFresh = (() => { try { return () => { fresh = { run: local }; }; } finally { empty(); fresh ??= { run: spin }; } })();
fresh.run();

let stable = { run: spin };
const resetStable = (() => { try { return () => { stable = { run: local }; }; } finally { stable ??= { run: local }; } })();
stable.run();

let changed = { run: local };
const resetChanged = (() => { try { return () => { changed = { run: local }; }; } finally { changed.run = spin; changed ??= { run: local }; } })();
changed.run();

let other = { run: spin };
const resetOther = (() => { try { return () => { other = {}; }; } finally { other.tag = local; other ??= {}; } })();
other.run();

let unknown = { run: spin };
const resetUnknown = (() => { try { return () => { unknown = {}; }; } finally { unknown[field] = local; unknown ??= {}; } })();
unknown.run();

let later = { run: local };
function clearLater() { later = null; }
const resetLater = (() => { try { return () => { later = {}; }; } finally { clearLater(); later ??= { run: spin }; later.run = local; } })();
later.run();

let late = { run: local };
const resetLate = (() => { try { return () => { late = {}; }; } finally { late ??= {}; late.run(); late.run = spin; } })();
late.run();

let early = { run: spin };
const resetEarly = (() => { try { return () => { early = {}; }; } finally { early ??= {}; early.run(); early.run = local; } })();
early.run();

let factory = spin;
const resetFactory = (() => { try { return () => { factory = local; }; } finally { factory.label = "configured"; factory ??= local; } })();
factory();
