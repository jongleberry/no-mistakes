import { createRequire } from "node:module";

function fromArgument(URL: typeof globalThis.URL) {
  const load = createRequire(new URL("../other/entry.mjs", import.meta.url));
  load("#exact");
}
