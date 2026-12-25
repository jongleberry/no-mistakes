import { readFileSync } from "node:fs";

export const secret = readFileSync("data/route.json", "utf8");
export const ignored = readFileSync("data/ignored.json", "utf8");
