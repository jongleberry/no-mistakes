import { query } from "@example/db";

async function closure_above() {
    /* deadlock-safe: caller orders batch keys */
    const load = () =>
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function closure_same() {
    /* deadlock-safe: caller orders batch keys */ const load = () =>
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function closure_inside() {
    const load = () =>
      query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function closure_after() {
    const load = () =>
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: caller orders batch keys */
}

async function closure_gap() {
    /* deadlock-safe: caller orders batch keys */

    const load = () =>
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async function closure_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    const load = () =>
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}
