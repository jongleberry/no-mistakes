import { createRequire } from "node:module";
const load = createRequire(new URL("../other/entry.mjs", import.meta.url));
load("#node-array");
load("#export-array");
