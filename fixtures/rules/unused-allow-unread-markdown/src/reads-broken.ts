import { readFileSync } from "node:fs";

export const broken = readFileSync("docs/broken.md", "utf8");
