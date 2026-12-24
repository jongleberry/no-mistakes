import { query, sql } from "@example/db";

function returned(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    return sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`;
}
export async function runReturned(ids: string[]) {
    return query(returned(ids));
}

export async function runDeclared(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const statement = sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`;
    return query(statement);
}

function appended(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    return sql`SELECT id FROM accounts WHERE id = ANY(${ids})`.append(
        sql` FOR UPDATE`,
    );
}
export async function runAppended(ids: string[]) {
    return query(appended(ids));
}

export async function runBothMarked(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const statement = sql`SELECT id FROM accounts WHERE id = ANY(${ids})`;
    /* deadlock-safe: caller orders batch keys */
    statement.append(sql` FOR UPDATE`);
    return query(statement);
}

/* deadlock-safe: caller orders batch keys */
export const arrowBuilder = (ids: string[]) =>
    sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`;
export const runArrow = (ids: string[]) => query(arrowBuilder(ids));

function trailedReturn(ids: string[]) {
    return sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`; /* deadlock-safe: caller orders batch keys */
}
export const runTrailedReturn = (ids: string[]) => query(trailedReturn(ids));

export async function runTrailedConstant(ids: string[]) {
    const statement = sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`; /* deadlock-safe: caller orders batch keys */
    return query(statement);
}

export const trailedArrow = (ids: string[]) => sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`; /* deadlock-safe: caller orders batch keys */
export const runTrailedArrow = (ids: string[]) => query(trailedArrow(ids));
