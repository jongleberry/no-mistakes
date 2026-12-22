async fn closure_above() {
    /* deadlock-safe: caller orders batch keys */
    let load = ||
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async fn closure_same() {
    /* deadlock-safe: caller orders batch keys */ let load = ||
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async fn closure_inside() {
    let load = ||
        ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async fn closure_after() {
    let load = ||
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: caller orders batch keys */
}

async fn closure_gap() {
    /* deadlock-safe: caller orders batch keys */

    let load = ||
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

async fn closure_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    let load = ||
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}
