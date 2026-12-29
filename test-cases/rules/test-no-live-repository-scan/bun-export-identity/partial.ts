import { readdirSync } from "node:fs";
export function inventory() { return readdirSync(process.cwd()); }
export function count() { return 1; }
export function inspectTree() { return readdirSync(process.cwd()); }
