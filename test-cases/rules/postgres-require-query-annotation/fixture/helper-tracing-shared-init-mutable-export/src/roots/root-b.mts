import { query } from "@bench/db";
import { prefix, safePrefix } from "../shared/state.mjs";

export function handleB() {
  query(safePrefix + "SELECT 3");
  return query(prefix + "SELECT 4");
}
