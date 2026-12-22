import { query } from "@example/db";
import type { ExternalShelf } from "../omitted/open.ts";
export function readUnknown(shelf: ExternalShelf) {
  query(`WITH sample AS MATERIALIZED (SELECT * FROM ${shelf}) SELECT * FROM sample`);
}
