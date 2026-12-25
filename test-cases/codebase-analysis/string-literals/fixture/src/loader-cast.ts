import { createRequire } from "node:module";

const require = createRequire(import.meta.url) as NodeRequire;
export const loaded = require("./still-a-specifier");
