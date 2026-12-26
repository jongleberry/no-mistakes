import { createRequire } from "node:module";
const load = createRequire(new URL("./other/", import.meta.url));
load("./package.json");
