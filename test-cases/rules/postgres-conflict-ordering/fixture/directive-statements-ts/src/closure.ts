import { query } from "@example/db";

async function closure_above() {
    /* deadlock-safe: caller orders batch keys */
    const load = () =>
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

async function closure_same() {
    /* deadlock-safe: caller orders batch keys */ const load = () =>
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

async function closure_inside() {
    const load = () =>
      query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

async function closure_after() {
    const load = () =>
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); /* deadlock-safe: caller orders batch keys */
}

async function closure_gap() {
    /* deadlock-safe: caller orders batch keys */

    const load = () =>
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

async function closure_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    const load = () =>
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}
