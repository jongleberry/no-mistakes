import { readdirSync } from "node:fs";
readdirSync(process.cwd());
export function scan() { return readdirSync(process.cwd()); }
