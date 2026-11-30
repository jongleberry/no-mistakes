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
