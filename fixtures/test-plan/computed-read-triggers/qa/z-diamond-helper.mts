import { readFileSync } from "node:fs";
import { diamondOnly } from "../src/diamond-only.mts";

function computePath(name: string) {
  return `${process.cwd()}/${name}`;
}

export function loadDiamond(name: string) {
  return diamondOnly + readFileSync(computePath(name), "utf8");
}
