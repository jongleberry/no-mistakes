import { readdirSync } from "node:fs";
export function sweep() { return readdirSync(process.cwd()); }
export function list() { return readdirSync(process.cwd()); }
