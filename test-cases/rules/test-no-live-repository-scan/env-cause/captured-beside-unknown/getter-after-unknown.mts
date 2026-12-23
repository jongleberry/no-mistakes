import { readdirSync } from "node:fs";
import { getterRoot } from "./roots.mjs";

export function getterAfterUnknown(): string[] {
  readdirSync(unknownRoot);
  return readdirSync(capturedRoot());
}

function capturedRoot(): string {
  const captured = getterRoot();
  return captured;
}
