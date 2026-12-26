import { readdirSync } from "node:fs";
export function read() { return []; }
export function quiet() { return readdirSync(process.cwd()); }
export class Scanner { static read() { return readdirSync(process.cwd()); } }
