import { query } from "@example/db";

async function nested_above() {
    /* deadlock-safe: caller orders batch keys */
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE", [
      await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    ]);
}

async function nested_same() {
    /* deadlock-safe: caller orders batch keys */ query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE", [
      await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    ]);
}

async function nested_inside() {
    query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE", [
      await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    ]);
}

async function nested_after() {
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE", [
      await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    ]); /* deadlock-safe: caller orders batch keys */
}

async function nested_gap() {
    /* deadlock-safe: caller orders batch keys */

    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE", [
      await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    ]);
}

async function nested_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE", [
      await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    ]);
}
