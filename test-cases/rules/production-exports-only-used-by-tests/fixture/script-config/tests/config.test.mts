import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const config = require("../.dependency-cruiser.cjs");
console.log(config.forbidden, config.options);
console.log(require("../nested/settings.cjs").settings);
console.log(require("../other/settings.cjs").settings);
console.log(require("../src/module.js").value);
