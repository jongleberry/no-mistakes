async fn awaited_above() {
    /* deadlock-safe: caller orders batch keys */
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").execute(db).await;
}

async fn awaited_same() {
    /* deadlock-safe: caller orders batch keys */ ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").execute(db).await;
}

async fn awaited_inside() {
    ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").execute(db).await;
}

async fn awaited_after() {
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").execute(db).await; /* deadlock-safe: caller orders batch keys */
}

async fn awaited_gap() {
    /* deadlock-safe: caller orders batch keys */

    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").execute(db).await;
}

async fn awaited_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").execute(db).await;
}
