async fn chain_above() {
    /* deadlock-safe: caller orders batch keys */
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
        .bind(keys)
        .execute(db)
        .await;
}

async fn chain_same() {
    /* deadlock-safe: caller orders batch keys */ ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
        .bind(keys)
        .execute(db)
        .await;
}

async fn chain_inside() {
    ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
        .bind(keys)
        .execute(db)
        .await;
}

async fn chain_after() {
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
        .bind(keys)
        .execute(db)
        .await; /* deadlock-safe: caller orders batch keys */
}

async fn chain_gap() {
    /* deadlock-safe: caller orders batch keys */

    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
        .bind(keys)
        .execute(db)
        .await;
}

async fn chain_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
        .bind(keys)
        .execute(db)
        .await;
}
