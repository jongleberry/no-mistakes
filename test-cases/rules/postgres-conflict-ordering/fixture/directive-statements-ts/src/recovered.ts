import { query } from "@example/db";

/* deadlock-safe: caller orders batch keys */
const pending =
    query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
export const broken;
