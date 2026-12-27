"use strict";

// Share the import sources, but opt into each API separately. In particular,
// Bun exports both vi and a callable mock with a distinct module method.
const BUN = "bun:test";
const VITEST = "vitest";
const JEST = "@jest/globals";
const VI_MODULES = new Set([VITEST, BUN]);
const MOCK_NAMESPACES = new Set([VITEST, JEST]);
const EXPECT_MODULES = new Set([...VI_MODULES, JEST]);
const TEST_MODULES = new Set([...EXPECT_MODULES, "@playwright/test"]);
const RUNNER_MODULES = new Set([...VI_MODULES, "@playwright/test"]);
const MOCK_APIS = new Map([
  ["vi", VI_MODULES],
  ["jest", new Set([JEST, BUN])],
]);

function mockApi(source, name) {
  return MOCK_APIS.get(name)?.has(source) ?? false;
}

const BUN_CONDITIONS = new Set(["if", "todoIf"]);

module.exports = {
  BUN_CONDITIONS,
  MOCK_NAMESPACES,
  BUN,
  VI_MODULES,
  EXPECT_MODULES,
  TEST_MODULES,
  RUNNER_MODULES,
  MOCK_APIS,
  mockApi,
};
