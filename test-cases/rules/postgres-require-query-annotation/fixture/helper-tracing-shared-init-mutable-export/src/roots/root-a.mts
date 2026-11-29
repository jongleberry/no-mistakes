import { query } from "@bench/db";
import { clearPrefix, prefix, safePrefix } from "../shared/state.mjs";

export function handleA() {
  clearPrefix();
  query(safePrefix + "SELECT 1");
  return query(prefix + "SELECT 2");
}
