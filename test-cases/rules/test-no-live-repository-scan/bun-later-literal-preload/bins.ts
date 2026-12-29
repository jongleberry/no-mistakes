import { readdirSync } from "node:fs";
export function browse() { return readdirSync(process.cwd()); }
export function measure() { return 3; }
