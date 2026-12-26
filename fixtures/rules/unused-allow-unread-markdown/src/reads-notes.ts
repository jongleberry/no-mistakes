import { readFileSync } from "node:fs";

export const notes = readFileSync("docs/notes.md", "utf8");
