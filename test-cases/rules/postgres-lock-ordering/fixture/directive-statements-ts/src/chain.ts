import { query } from "@example/db";

async function chain_above() {
    /* deadlock-safe: caller orders batch keys */
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
      .then(collectRows)
      .catch(logFailure);
}

async function chain_same() {
    /* deadlock-safe: caller orders batch keys */ query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
      .then(collectRows)
      .catch(logFailure);
}

async function chain_inside() {
    query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
      .then(collectRows)
      .catch(logFailure);
}

async function chain_after() {
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
      .then(collectRows)
      .catch(logFailure); /* deadlock-safe: caller orders batch keys */
}

async function chain_gap() {
    /* deadlock-safe: caller orders batch keys */

    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
      .then(collectRows)
      .catch(logFailure);
}

async function chain_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
      .then(collectRows)
      .catch(logFailure);
}
