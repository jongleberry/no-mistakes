import * as esm from "@fixture/scanner";
const cjs = require("@fixture/scanner");

export function runConsumer() {
  return [esm, cjs];
}
