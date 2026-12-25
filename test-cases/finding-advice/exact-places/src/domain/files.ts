import { readFile } from "node:fs/promises";
import { existsSync } from "node:fs";

export const load = (path: string) => (existsSync(path) ? readFile(path) : undefined);
