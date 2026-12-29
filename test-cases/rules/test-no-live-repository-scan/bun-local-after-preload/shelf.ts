import { readdirSync } from "node:fs";
export function size() { return 1; }
export function direct() { return readdirSync(process.cwd()); }
export function indirect() { return readdirSync(process.cwd()); }
export function untouched() { return readdirSync(process.cwd()); }
export function early() { return readdirSync(process.cwd()); }
export function omitted() { return readdirSync(process.cwd()); }
export function earlyViaHelper() { return readdirSync(process.cwd()); }
export function omittedViaHelper() { return readdirSync(process.cwd()); }
