import { readdirSync } from "node:fs";
export function entries() { return readdirSync(process.cwd()); }
export function total() { return 0; }
