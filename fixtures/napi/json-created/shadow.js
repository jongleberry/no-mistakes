import { createRequire } from "node:module";
const require = createRequire(import.meta.url); function f(require) { return require("./package.json"); }
