import { readdirSync } from "node:fs";
export function sweep() { return readdirSync(process.cwd()); }
