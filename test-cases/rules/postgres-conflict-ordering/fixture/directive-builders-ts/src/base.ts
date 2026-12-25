import { sql } from "@example/db";

export function shared(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    return sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`;
}
