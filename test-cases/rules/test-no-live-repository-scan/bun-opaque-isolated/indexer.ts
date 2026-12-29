import { readdirSync } from "node:fs";
export function entries() { return readdirSync(process.cwd()); }
export function viaRelay() { return readdirSync(process.cwd()); }
export function atSetup() { return readdirSync(process.cwd()); }
