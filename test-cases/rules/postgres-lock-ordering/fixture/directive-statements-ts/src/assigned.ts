import { query } from "@example/db";

async function assigned_above() {
    /* deadlock-safe: caller orders batch keys */
    const rows =
      await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function assigned_same() {
    /* deadlock-safe: caller orders batch keys */ const rows =
      await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function assigned_inside() {
    const rows =
      await query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function assigned_after() {
    const rows =
      await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: caller orders batch keys */
}

async function assigned_gap() {
    /* deadlock-safe: caller orders batch keys */

    const rows =
      await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function assigned_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    const rows =
      await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}
