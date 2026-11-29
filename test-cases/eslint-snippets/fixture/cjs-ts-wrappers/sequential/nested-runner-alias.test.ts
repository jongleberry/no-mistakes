import { test } from "vitest";
function run() {
  const nested = test;
  nested.sequential("case", () => {});
}

function register() {
  let { test: localRunner } = require("vitest");
  localRunner.sequential("case", () => {});
}
