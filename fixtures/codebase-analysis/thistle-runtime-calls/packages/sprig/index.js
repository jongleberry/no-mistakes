import { readdirSync } from "node:fs";
export function read() { return readdirSync(process.cwd()); }
