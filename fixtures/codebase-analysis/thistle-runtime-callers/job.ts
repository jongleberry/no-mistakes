import { readdir } from "node:fs/promises";
export function job(root: string) { return readdir(root); }
