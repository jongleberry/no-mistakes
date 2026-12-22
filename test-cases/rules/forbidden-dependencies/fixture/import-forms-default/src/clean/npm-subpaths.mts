import processPolyfill from "process/browser";
import punycodePkg from "punycode/";
import type { ProcessShape } from "process/browser";
import type { PunycodeShape } from "punycode/";

export * from "process/browser";
export * from "punycode/";

export async function loadNpmSubpaths(
  proc: ProcessShape | null,
  puny: PunycodeShape | null,
) {
  const cjsProcess = require("process/browser");
  const cjsPunycode = require("punycode/");
  const dynProcess = await import("process/browser");
  const dynPunycode = await import("punycode/");
  return [processPolyfill, punycodePkg, proc, puny, cjsProcess, cjsPunycode, dynProcess, dynPunycode];
}
