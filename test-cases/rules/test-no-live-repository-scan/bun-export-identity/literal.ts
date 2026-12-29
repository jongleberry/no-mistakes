import { readdirSync } from "node:fs";
export function inventory() { return readdirSync(process.cwd()); }
