import { query, sql } from "@example/db";
import { computed, optional, plain } from "./exports";
query(sql`SELECT * FROM a WHERE ${computed}`);
query(sql`SELECT * FROM b WHERE ${optional}`);
query(sql`SELECT * FROM c WHERE ${plain}`);
