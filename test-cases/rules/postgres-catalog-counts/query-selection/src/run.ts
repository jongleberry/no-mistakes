import { query } from "@example/db";
import { type catalog as shelves } from "../omitted/index.ts";

export function readShelf(shelf: (typeof shelves)[number]) {
  query(`WITH sample AS MATERIALIZED (SELECT * FROM ${shelf}) SELECT * FROM sample`);
  query(`SELECT * FROM ${shelf}`);
}
