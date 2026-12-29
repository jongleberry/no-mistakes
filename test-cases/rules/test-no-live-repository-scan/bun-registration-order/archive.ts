import { readdirSync } from "node:fs";
export function size() { return 1; }
export function duringSetup() { return readdirSync(process.cwd()); }
export function duringTest() { return readdirSync(process.cwd()); }
export function throughHelper() { return readdirSync(process.cwd()); }
export function replaced() { return readdirSync(process.cwd()); }
