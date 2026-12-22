import { query } from "@example/db";
import { bins } from "./part.ts";

export function sample(key: string) {
  const bin = bins.find(b => b.key === key);
  if (!bin) return;
  query(`WITH sample AS MATERIALIZED (SELECT * FROM ${bin.name}) SELECT * FROM sample CROSS JOIN LATERAL (SELECT 1) AS detail`);
  query(`SELECT 1`);
}

export function unknown(statement: string) {
  query(statement);
}
