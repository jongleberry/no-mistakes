import { query, sql } from "@example/db";
import { shared } from "./base";

function marked(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    return sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`;
}
function bare(ids: string[]) {
    return sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`;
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
    const statement = sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id)`;
    statement.append(sql` ON CONFLICT (id) DO NOTHING`);
    return query(statement);
}

export async function runTwoInOne(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const first = sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`, second = sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`;
    await query(first);
    await query(second);
}

export async function runImported(ids: string[]) {
    return query(shared(ids));
}

const TAIL = sql` ON CONFLICT (id) DO NOTHING`;
export async function runConstantTail(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const statement = sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id)${TAIL}`;
    return query(statement);
}

export async function runOtherLine(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const first = sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`,
        second = sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`;
    await query(first);
    await query(second);
}

const TEXT_TAIL = ' ON CONFLICT (id) DO NOTHING';
export async function runTextTail(ids: string[]) {
    /* deadlock-safe: caller orders batch keys */
    const statement = `INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id)${TEXT_TAIL}`;
    return query(statement, [ids]);
}

/* deadlock-safe: a marker above an arrow does not reach the query it runs */
export const runsItself = (ids: string[]) => query(sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`);

/* deadlock-safe: caller orders batch keys */
export const markedNeighbour = (ids: string[]) => sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`;
export const bareNeighbour = (ids: string[]) => sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`;
export const runNeighbour = (ids: string[]) => query(bareNeighbour(ids));

function lineMarked(ids: string[]) {
    return sql`INSERT INTO items (id) SELECT i.id FROM unnest(${ids}::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING`; // deadlock-safe: a line comment is not a marker
}
export const runLineMarked = (ids: string[]) => query(lineMarked(ids));
