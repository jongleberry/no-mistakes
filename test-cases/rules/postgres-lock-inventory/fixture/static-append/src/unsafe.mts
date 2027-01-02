import sql from "sql-template-strings";
import { query } from "@example/db";
import { exposed } from "./shared.mjs";
import { forwarded } from "./forward.mjs";
import { optional, shadow, dynamic, mutable } from "./variants.mjs";

query(sql`SELECT id FROM items`.append(exposed)); // GAP
query(sql`SELECT id FROM items`.append(forwarded)); // GAP
query(sql`SELECT id FROM items`.append?.(optional)); // GAP
query(sql`SELECT id FROM items`.append(dynamic)); // GAP
query(sql`SELECT id FROM items`.append(mutable)); // GAP
function read(shadow) {
  query(sql`SELECT id FROM items`.append(shadow)); // GAP
}

import { lazy } from "./lazy.mjs";
query(sql`SELECT id FROM items`.append(lazy)); // GAP

import { reassigned } from "./variants.mjs";
reassigned = runtime();
query(sql`SELECT id FROM items`.append(reassigned)); // GAP
