import { readFileSync } from "node:fs";

export const banner = readFileSync(new URL("./banner.svg", import.meta.url), "utf8");
