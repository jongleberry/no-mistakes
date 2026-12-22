import { query } from "@example/db";

async function array_above() {
    /* deadlock-safe: caller orders batch keys */
    await Promise.all([
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    ]);
}

async function array_same() {
    /* deadlock-safe: caller orders batch keys */ await Promise.all([
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    ]);
}

async function array_inside() {
    await Promise.all([
      query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    ]);
}

async function array_after() {
    await Promise.all([
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    ]); /* deadlock-safe: caller orders batch keys */
}

async function array_gap() {
    /* deadlock-safe: caller orders batch keys */

    await Promise.all([
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    ]);
}

async function array_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    await Promise.all([
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    ]);
}
