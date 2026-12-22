async fn callback_above() {
    /* deadlock-safe: caller orders batch keys */
    schedule(|| {
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    });
}

async fn callback_same() {
    /* deadlock-safe: caller orders batch keys */ schedule(|| {
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    });
}

async fn callback_inside() {
    schedule(|| {
        ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    });
}

async fn callback_after() {
    schedule(|| {
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    }); /* deadlock-safe: caller orders batch keys */
}

async fn callback_gap() {
    /* deadlock-safe: caller orders batch keys */

    schedule(|| {
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    });
}

async fn callback_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    schedule(|| {
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    });
}
