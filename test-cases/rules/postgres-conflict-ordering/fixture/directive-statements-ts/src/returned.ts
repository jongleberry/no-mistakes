import { query } from "@example/db";

async function returned_above() {
    /* deadlock-safe: caller orders batch keys */
    return (
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    );
}

async function returned_same() {
    /* deadlock-safe: caller orders batch keys */ return (
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    );
}

async function returned_inside() {
    return (
      query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    );
}

async function returned_after() {
    return (
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    ); /* deadlock-safe: caller orders batch keys */
}

async function returned_gap() {
    /* deadlock-safe: caller orders batch keys */

    return (
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    );
}

async function returned_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    return (
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    );
}
