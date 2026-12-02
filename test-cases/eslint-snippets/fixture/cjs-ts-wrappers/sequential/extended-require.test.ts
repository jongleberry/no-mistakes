const source = "vitest";
const ns = require(source);
const run = ns.test.extend({});
run.sequential("unknown", () => {});

const known = require("vitest");
const knownRun = known.test.extend({});
knownRun.sequential("known", () => {});

const commaRun = (0, ns.test.extend)({});
commaRun.sequential("comma wrapped", () => {});

{
  const blockRun = ns.test.extend({});
  blockRun.sequential("top-level block", () => {});
}

const { test: destructured } = (0, ns);
destructured.sequential("sequence initializer", () => {});
const { default: wrappedDefault } = (0, require(source));
wrappedDefault.test.sequential("opaque wrapped default", () => {});
const { default: directDefault } = require(source);
directDefault.test.sequential("opaque direct default", () => {});
const { default: knownDefault } = (0, require("vitest"));
knownDefault.test.sequential("static wrapped default", () => {});

const { suite: customRunner } = (0, require(source));
customRunner.sequential("opaque wrapped custom export", () => {});
const { suite: staticSuite } = (0, require("vitest"));
staticSuite.sequential("static non-runner", () => {});
const { group: { suite: nestedSuite } } = (0, require(source));
nestedSuite.sequential("nested destructure", () => {});
function localRegistration() {
  const { suite: localSuite } = (0, require(source));
  localSuite.sequential("function-local destructure", () => {});
}

const { ...restNamespace } = (0, require(source));
restNamespace.test.sequential("opaque wrapped rest namespace", () => {});
const { ...knownRest } = (0, require("vitest"));
knownRest.test.sequential("static wrapped rest namespace", () => {});
const { group: { ...nestedRest } } = (0, require(source));
nestedRest.test.sequential("nested rest namespace", () => {});
