import { query } from "@example/db";

export function readBatch() {
  return query("SELECT 1");
}
