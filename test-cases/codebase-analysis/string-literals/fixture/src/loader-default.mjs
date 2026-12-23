import Module from "module";

const require = Module.createRequire(import.meta.url);
export const loaded = require("./still-a-specifier");
