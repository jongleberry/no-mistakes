import sql from "sql-template-strings";
import { query } from "@example/db";
import { columns, lock as suffix, unknown, changed, local } from "./parts.mjs";
import { missing } from "./absent.mjs";

query(sql`UPDATE items SET label = ${label} WHERE id = ${id}`.append(columns));
query(sql`SELECT id FROM items`.append(suffix)); // LOCK
query(sql`SELECT id FROM items`.append(unknown)); // GAP
query(sql`SELECT id FROM items`.append(changed)); // GAP
query(sql`SELECT id FROM items`.append(local)); // GAP
query(sql`SELECT id FROM items`.append(missing)); // GAP
