import { readdirSync } from "node:fs";
import { getterRoot } from "./roots.mjs";

export function getterBeforeUnknown(): string[] {
  readdirSync(capturedRoot());
  return readdirSync(unknownRoot);
}

function capturedRoot(): string {
  const captured = getterRoot();
  return captured;
}
