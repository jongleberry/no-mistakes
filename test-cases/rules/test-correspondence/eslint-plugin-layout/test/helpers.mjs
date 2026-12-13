import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
export const plugin = require("../src/index.js");
