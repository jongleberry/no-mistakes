import * as nodeModule from "node:module";

const require = nodeModule.createRequire(import.meta.url);
export const loaded = require("./still-a-specifier");
