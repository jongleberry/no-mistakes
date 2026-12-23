import def, { "string name" as named } from "./import-source";
import data from "./data.json" with { type: "json" };
import "./side-effect";
export * from "./export-all";
export * as "namespace name" from "./export-namespace";
export { "from name" as "to name" } from "./export-from";
const local = 1;
export { local as "local name" };
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const pkg = require("./required-after-create");
const lazy = () => import("./dynamic");
const template = () => import(`./dynamic-template`);
const json = () => import("./dynamic.json", { with: { type: "json" } });
const asserted = () => import(("./asserted.json" as string), { assert: { type: "json" }, note: "kept option" });
export default [def, named, data, pkg, lazy, template, json, asserted, "kept default export"];
