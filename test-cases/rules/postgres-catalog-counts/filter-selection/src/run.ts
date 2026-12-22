import { query } from "@example/db";
import { shelves } from "../omitted/shelves.ts";

const published = shelves.filter(name => name !== "drafts");

export function readShelf(shelf: (typeof published)[number]) {
  query(`WITH sample AS MATERIALIZED (SELECT * FROM ${shelf}) SELECT * FROM sample`);
  query(`SELECT * FROM ${shelf}`);
}
