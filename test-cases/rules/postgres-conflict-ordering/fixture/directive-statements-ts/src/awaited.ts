import { query } from "@example/db";

async function awaited_above() {
    /* deadlock-safe: caller orders batch keys */
    await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

async function awaited_same() {
    /* deadlock-safe: caller orders batch keys */ await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

async function awaited_inside() {
    await query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

async function awaited_after() {
    await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); /* deadlock-safe: caller orders batch keys */
}

async function awaited_gap() {
    /* deadlock-safe: caller orders batch keys */

    await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

async function awaited_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}
