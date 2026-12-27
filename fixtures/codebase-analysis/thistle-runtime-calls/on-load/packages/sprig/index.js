import { readdirSync } from "node:fs";
import { sweep, list } from "./tasks.js";
export function enumerate(cb) { return cb(process.cwd()); }
export function dispatch(cb) { return cb(); }
enumerate(readdirSync);
const options = globalThis.options ?? { task: sweep };
dispatch(options.task ?? list);
