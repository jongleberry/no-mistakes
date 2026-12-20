import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const config = require("../config.cjs");
const y = createRequire(import.meta.url)("../y.cjs");
console.log(config.rules, y.value);
