async fn plain_above() {
    /* deadlock-safe: caller orders batch keys */
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async fn plain_same() {
    /* deadlock-safe: caller orders batch keys */ ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async fn plain_inside() {
    ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async fn plain_after() {
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: caller orders batch keys */
}

async fn plain_gap() {
    /* deadlock-safe: caller orders batch keys */

    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async fn plain_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}
