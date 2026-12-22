import { query } from "@example/db";
import type { Shelf } from "../omitted/shelves.ts";

export function readShelf(shelf: Shelf) {
  query(`WITH sample AS MATERIALIZED (SELECT * FROM ${shelf}) SELECT * FROM sample`);
  query(`SELECT * FROM ${shelf}`);
}
