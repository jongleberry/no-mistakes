import { query, sql } from "@example/db";
import { shared } from "./base";

function marked(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    return sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`;
}
function bare(ids: string[]) {
    return sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`;
}
export async function runMarked(ids: string[]) {
    return query(marked(ids));
}
export async function runBare(ids: string[]) {
    return query(bare(ids));
}

export async function runEither(ids: string[], own: boolean) {
    const statement = own ? marked(ids) : bare(ids);
    return query(statement);
}

export async function runPartlyMarked(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const statement = sql`SELECT id FROM accounts WHERE id = ANY(${ids})`;
    statement.append(sql` FOR UPDATE`);
    return query(statement);
}

export async function runTwoInOne(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const first = sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`, second = sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`;
    await query(first);
    await query(second);
}

export async function runImported(ids: string[]) {
    return query(shared(ids));
}

const TAIL = sql` FOR UPDATE`;
export async function runConstantTail(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const statement = sql`SELECT id FROM accounts WHERE id = ANY(${ids})${TAIL}`;
    return query(statement);
}

export async function runOtherLine(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const first = sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`,
        second = sql`SELECT id FROM accounts WHERE id = ANY(${ids}) FOR UPDATE`;
    await query(first);
    await query(second);
}

const TEXT_TAIL = ' FOR UPDATE';
export async function runTextTail(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const statement = `SELECT id FROM accounts WHERE id = ANY($1)${TEXT_TAIL}`;
    return query(statement, [ids]);
}
