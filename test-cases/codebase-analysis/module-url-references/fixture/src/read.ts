import { readFileSync } from "node:fs";

export const logo = readFileSync(new URL("./logo.svg", import.meta.url), "utf8");
