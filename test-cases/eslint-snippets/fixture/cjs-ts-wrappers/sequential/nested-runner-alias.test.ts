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

function registerMember(source: string) {
  const runner = require(source).test;
  runner.sequential("case", () => {});
  const alias = runner;
  alias.sequential("alias", () => {});
}

const namespace = require("vitest");
function registerReassigned(replacement: typeof import("vitest").test) {
  let { test: run } = namespace;
  run = replacement;
  run.sequential("case", () => {});
}
