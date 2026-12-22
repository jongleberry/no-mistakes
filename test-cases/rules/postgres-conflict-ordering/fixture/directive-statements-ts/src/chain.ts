import { query } from "@example/db";

async function chain_above() {
    /* deadlock-safe: caller orders batch keys */
    query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
      .then(collectRows)
      .catch(logFailure);
}

async function chain_same() {
    /* deadlock-safe: caller orders batch keys */ query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
      .then(collectRows)
      .catch(logFailure);
}

async function chain_inside() {
    query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
      .then(collectRows)
      .catch(logFailure);
}

async function chain_after() {
    query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
      .then(collectRows)
      .catch(logFailure); /* deadlock-safe: caller orders batch keys */
}

async function chain_gap() {
    /* deadlock-safe: caller orders batch keys */

    query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
      .then(collectRows)
      .catch(logFailure);
}

async function chain_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
      .then(collectRows)
      .catch(logFailure);
}
