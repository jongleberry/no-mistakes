import { query, sql } from "@example/db";

function returned(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    return sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`;
}
export async function runReturned(ids: string[]) {
    return query(returned(ids));
}

export async function runDeclared(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const statement = sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`;
    return query(statement);
}

function appended(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    return sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id)`.append(
        sql` ON CONFLICT (id) DO NOTHING`,
    );
}
export async function runAppended(ids: string[]) {
    return query(appended(ids));
}

export async function runBothMarked(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const statement = sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id)`;
    /* deadlock-safe: caller orders batch keys */
    statement.append(sql` ON CONFLICT (id) DO NOTHING`);
    return query(statement);
}

/* deadlock-safe: caller orders batch keys */
export const arrowBuilder = (ids: string[]) =>
    sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`;
export const runArrow = (ids: string[]) => query(arrowBuilder(ids));
