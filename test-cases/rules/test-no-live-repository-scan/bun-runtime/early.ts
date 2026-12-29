import { readdirSync } from "node:fs";
export function early() { return readdirSync(process.cwd()); }
