import { query } from "@example/db";

async function callback_above() {
    /* deadlock-safe: caller orders batch keys */
    schedule(async () => {
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    });
}

async function callback_same() {
    /* deadlock-safe: caller orders batch keys */ schedule(async () => {
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    });
}

async function callback_inside() {
    schedule(async () => {
      query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    });
}

async function callback_after() {
    schedule(async () => {
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    }); /* deadlock-safe: caller orders batch keys */
}

async function callback_gap() {
    /* deadlock-safe: caller orders batch keys */

    schedule(async () => {
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    });
}

async function callback_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    schedule(async () => {
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    });
}
