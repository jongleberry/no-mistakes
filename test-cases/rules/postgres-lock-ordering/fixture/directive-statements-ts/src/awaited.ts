import { query } from "@example/db";

async function awaited_above() {
    /* deadlock-safe: caller orders batch keys */
    await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function awaited_same() {
    /* deadlock-safe: caller orders batch keys */ await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function awaited_inside() {
    await query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function awaited_after() {
    await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: caller orders batch keys */
}

async function awaited_gap() {
    /* deadlock-safe: caller orders batch keys */

    await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function awaited_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}
