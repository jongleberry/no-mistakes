import { query } from "@example/db";
import { shelves } from "../omitted/shelves.ts";

export function readShelf(key: string) {
  const shelf = shelves.find(row => row.key === key);
  if (!shelf) return;
  query(`WITH sample AS MATERIALIZED (SELECT * FROM ${shelf.name}) SELECT * FROM sample`);
  query(`SELECT * FROM ${shelf.name}`);
}
