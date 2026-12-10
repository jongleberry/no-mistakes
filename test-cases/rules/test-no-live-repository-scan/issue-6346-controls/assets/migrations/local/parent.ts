import { readdirSync } from "node:fs";
import path from "node:path";

export function readParentOfAsset() {
  return readdirSync(path.dirname(path.join(import.meta.dirname, "..")));
}

export function readAssetContainingChild() {
  return readdirSync(path.dirname(path.join(import.meta.dirname, "child.sql")));
}
