import { loom as spin } from "weaving";

let assigned = local;
(() => { try { assigned = spin; return; } finally { assigned ??= local; } })();
assigned();

let unresolved = local;
(() => { try { unresolved = unknown; } finally { unresolved ??= spin; } })();
unresolved();

let early = spin;
function runEarly() { early(); }
runEarly();
(() => { try { early = null; } finally { early ??= local; } })();

let late = spin;
function runLate() { late(); }
(() => { try { late = null; } finally { late ??= local; } })();
runLate();

let escaped = spin;
function runLater() { escaped(); }
schedule(runLater);
(() => { try { escaped = null; } finally { escaped ??= local; } })();

let retained = spin;
const clear = (() => { try { return () => { retained = null; }; } finally { retained ??= local; } })();
retained();
clear();

let replaced = spin;
const replace = (() => { try { return () => { replaced = local; }; } finally { replaced ??= local; } })();
replace();
replaced();

let same = spin;
((flag) => { try { return; } finally { if (flag) same = spin; } })(unknown);
same();

let mixed = spin;
((flag) => { try { return; } finally { if (flag) mixed = local; } })(unknown);
mixed();

let reset = local;
(() => { try { reset = null; } finally { reset ??= spin; } })();
reset();

let restored = local;
function runRestored() { restored(); }
(() => { try { restored = null; } finally { restored ??= spin; } })();
runRestored();

let delayed = local;
function delayedRun() { delayed(); }
schedule(delayedRun);
(() => { try { delayed = null; } finally { delayed ??= spin; } })();

let neverCleared = spin;
const unused = (() => { try { return () => { neverCleared = null; }; } finally { neverCleared ??= local; } })();
neverCleared();

let kept = local;
function runKept() { kept(); }
(() => { try { kept = spin; } finally { kept ||= local; } })();
runKept();

let conditional = local;
if (unknown) (() => { try { conditional = spin; } finally { conditional ??= local; } })();
conditional();

let uncertain = spin;
const maybeClear = (() => { try { return () => { uncertain = null; }; } finally { uncertain ??= local; } })();
schedule(maybeClear);
uncertain();

let restoredEarly = local;
function beforeRestore() { restoredEarly(); }
beforeRestore();
(() => { try { restoredEarly = null; } finally { restoredEarly ??= spin; } })();

let mixedReverse = local;
((flag) => { try { return; } finally { if (flag) mixedReverse = spin; } })(unknown);
mixedReverse();

let optionalReset = local;
function runOptional() { optionalReset(); }
if (unknown) (() => { try { optionalReset = null; } finally { optionalReset ??= spin; } })();
runOptional();

let installed = null;
const preserve = (() => { try { return () => { installed ??= local; }; } finally { installed ??= spin; } })();
preserve();
installed();

let hoisted = spin;
const erase = (() => { try { return () => { hoisted = local; }; } finally { hoisted ??= local; } })();
runHoisted();
erase();
function runHoisted() { hoisted(); }

let hoistedLate = spin;
const eraseFirst = (() => { try { return () => { hoistedLate = local; }; } finally { hoistedLate ??= local; } })();
function runAfter() { hoistedLate(); }
eraseFirst();
runAfter();

let topLevel = spin;
try {} finally { topLevel ??= local; }
topLevel();

function namedLocal() {}
let alreadySet = namedLocal;
const keepLocal = (() => { try { return () => { alreadySet ??= namedLocal; }; } finally { alreadySet ??= spin; } })();
alreadySet();
keepLocal();
alreadySet();

let nested = null;
const resetNested = (() => { try { return () => { nested ??= local; (() => { nested = local; })(); }; } finally { nested ??= spin; } })();
resetNested();
nested();

let inner = spin;
(() => {
  const resetInner = (() => { try { return () => { inner = local; }; } finally { inner ??= local; } })();
  inner();
  resetInner();
  inner();
})();

let original = spin;
const clearOriginal = (() => { try { return () => { original = local; }; } finally { original ??= spin; } })();
original();
clearOriginal();
original();

let published = null;
export { published };
(() => {
  const hide = (() => { try { return () => { published = local; }; } finally { published ??= spin; } })();
  hide();
})();

let exposed = null;
export { exposed };
(() => {
  const unusedReset = (() => { try { return () => { exposed = local; }; } finally { exposed ??= spin; } })();
})();

let reaffirmed = null;
export { reaffirmed };
const repeat = (() => { try { return () => { reaffirmed = spin; }; } finally { reaffirmed ??= spin; } })();
repeat();

import * as safe from "node:util";
let namespace = safe;
const unusedNamespace = (() => { try { return () => { namespace = local; }; } finally { namespace ??= spin; } })();
export { namespace };

let cleared = safe;
cleared = null;
const unusedCleared = (() => { try { return () => { cleared = local; }; } finally { cleared ??= spin; } })();
export { cleared };

let maybeNamespace = safe;
if (unknown) maybeNamespace = null;
const unusedMaybe = (() => { try { return () => { maybeNamespace = local; }; } finally { maybeNamespace ??= spin; } })();
export { maybeNamespace };

let retainedImport = spin;
const unusedImport = (() => { try { return () => { retainedImport = local; }; } finally { retainedImport ??= safe; } })();
retainedImport();
export { retainedImport };

let resetImport = spin;
const discardImport = (() => { try { return () => { resetImport = local; }; } finally { resetImport ||= safe; } })();
resetImport();
discardImport();
resetImport();
export { resetImport };

let tools = { run: spin };
const unusedTools = (() => { try { return () => { tools = { run: local }; }; } finally { tools ??= { run: local }; } })();
tools.run();

let items = [spin];
const clearItems = (() => { try { return () => { items = [local]; }; } finally { items ||= [local]; } })();
items[0]();
clearItems();
items[0]();
