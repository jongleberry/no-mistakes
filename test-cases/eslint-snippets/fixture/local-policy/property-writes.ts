import { loom } from "weaving";

// Overwritten before export: should not report.
const clearedBox = {};
clearedBox.tool = loom;
clearedBox.tool = undefined;
export { clearedBox };

// Write inside an uncalled function: should not report.
const unusedBox = {};
function neverCalled() {
  unusedBox.tool = loom;
}
export { unusedBox };

// Literal factory property replaced by a stub: should not report.
const stubbedKit = { loom };
stubbedKit.loom = () => {};
export { stubbedKit };

// Counter-case: conditional overwrite is not definite -> must report.
const maybeClearedBox = {};
maybeClearedBox.tool = loom;
if (globalThis.flag) {
  maybeClearedBox.tool = undefined;
}
export { maybeClearedBox };

// Counter-case: write inside a called helper -> must report.
const calledBox = {};
function attach() {
  calledBox.tool = loom;
}
attach();
export { calledBox };

// Counter-case: overwriting a different property leaves the factory -> must report.
const otherPropKit = { loom };
otherPropKit.other = () => {};
export { otherPropKit };
