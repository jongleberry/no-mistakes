import { createRequire } from "node:module";
const load = createRequire(new URL("./other/main.js", import.meta.url)); load("./package.json");
