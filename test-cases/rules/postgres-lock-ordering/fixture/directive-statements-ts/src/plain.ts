import { query } from "@example/db";

async function plain_above() {
    /* deadlock-safe: caller orders batch keys */
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function plain_same() {
    /* deadlock-safe: caller orders batch keys */ query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function plain_inside() {
    query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function plain_after() {
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: caller orders batch keys */
}

async function plain_gap() {
    /* deadlock-safe: caller orders batch keys */

    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function plain_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}
