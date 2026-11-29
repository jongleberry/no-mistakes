import { test } from "vitest";
function run() {
  const nested = test;
  nested.sequential("case", () => {});
}

function register() {
  let { test: localRunner } = require("vitest");
  localRunner.sequential("case", () => {});
}

function registerDerived(source: string) {
  const namespace = require(source);
  const runner = namespace.test.extend({});
  runner.sequential("case", () => {});
}
