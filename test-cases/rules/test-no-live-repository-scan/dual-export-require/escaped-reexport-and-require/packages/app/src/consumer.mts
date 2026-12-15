import { scanImpl } from "@fixture/scanner";
const escaped = [scanImpl];
const cjs = require("@fixture/scanner");

export function runConsumer() {
  return [escaped, cjs];
}
