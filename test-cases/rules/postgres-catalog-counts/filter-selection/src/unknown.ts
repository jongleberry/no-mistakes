import { query } from "@example/db";

export function readUnknown(shelf: string) {
  query(`WITH sample AS MATERIALIZED (SELECT * FROM ${shelf}) SELECT * FROM sample`);
}
