import { createRequire } from "node:module";
const load = createRequire("file:///outside-workspace/entry.mjs");
load("#local");
const absolute = createRequire("/outside-workspace/entry.cjs");
absolute("#local");
