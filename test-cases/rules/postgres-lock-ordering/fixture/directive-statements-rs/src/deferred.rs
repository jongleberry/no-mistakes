async fn deferred_above() {
    /* deadlock-safe: caller orders batch keys */
    let batch =
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    batch.fetch_all(db).await;
}

async fn deferred_same() {
    /* deadlock-safe: caller orders batch keys */ let batch =
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    batch.fetch_all(db).await;
}

async fn deferred_inside() {
    let batch =
        ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    batch.fetch_all(db).await;
}

async fn deferred_after() {
    let batch =
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: caller orders batch keys */
    batch.fetch_all(db).await;
}

async fn deferred_gap() {
    /* deadlock-safe: caller orders batch keys */

    let batch =
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    batch.fetch_all(db).await;
}

async fn deferred_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    let batch =
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    batch.fetch_all(db).await;
}
