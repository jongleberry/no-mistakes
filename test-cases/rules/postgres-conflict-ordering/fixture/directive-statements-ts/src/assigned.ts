import { query } from "@example/db";

async function assigned_above() {
    /* deadlock-safe: caller orders batch keys */
    const rows =
      await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

async function assigned_same() {
    /* deadlock-safe: caller orders batch keys */ const rows =
      await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

async function assigned_inside() {
    const rows =
      await query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

async function assigned_after() {
    const rows =
      await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); /* deadlock-safe: caller orders batch keys */
}

async function assigned_gap() {
    /* deadlock-safe: caller orders batch keys */

    const rows =
      await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

async function assigned_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    const rows =
      await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}
