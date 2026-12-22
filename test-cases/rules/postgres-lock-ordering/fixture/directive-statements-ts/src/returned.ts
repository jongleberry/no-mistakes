import { query } from "@example/db";

async function returned_above() {
    /* deadlock-safe: caller orders batch keys */
    return (
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    );
}

async function returned_same() {
    /* deadlock-safe: caller orders batch keys */ return (
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    );
}

async function returned_inside() {
    return (
      query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    );
}

async function returned_after() {
    return (
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    ); /* deadlock-safe: caller orders batch keys */
}

async function returned_gap() {
    /* deadlock-safe: caller orders batch keys */

    return (
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    );
}

async function returned_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    return (
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    );
}
