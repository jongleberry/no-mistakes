import { readdirSync } from "node:fs";
export function inventory() { return readdirSync(process.cwd()); }
export function inspectTree() { return readdirSync(process.cwd()); }
