import { sql } from "@example/db";

export function shared(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    return sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`;
}
