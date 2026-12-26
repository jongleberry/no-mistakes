import { readdirSync } from "node:fs";
export function read() { return readdirSync(process.cwd()); }
export function quiet() { return []; }
export class Scanner { static read() { return readdirSync(process.cwd()); } }
