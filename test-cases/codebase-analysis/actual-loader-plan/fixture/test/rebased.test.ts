import { createRequire } from "node:module";
const load = createRequire(new URL("../src/loader.cjs", import.meta.url));
const n = load("./m").other;
