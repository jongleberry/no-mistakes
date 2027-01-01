import { readFileSync } from "node:fs";
import { shared } from "../src/shared.mts";

function computePath(name: string) {
  return `${process.cwd()}/${name}`;
}

export function loadDynamic(name: string) {
  return shared + readFileSync(computePath(name), "utf8");
}
