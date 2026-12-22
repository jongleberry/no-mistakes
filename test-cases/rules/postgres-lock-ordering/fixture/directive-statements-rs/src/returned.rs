async fn returned_above() {
    /* deadlock-safe: caller orders batch keys */
    return (
      ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    );
}

async fn returned_same() {
    /* deadlock-safe: caller orders batch keys */ return (
      ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    );
}

async fn returned_inside() {
    return (
      ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    );
}

async fn returned_after() {
    return (
      ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    ); /* deadlock-safe: caller orders batch keys */
}

async fn returned_gap() {
    /* deadlock-safe: caller orders batch keys */

    return (
      ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    );
}

async fn returned_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    return (
      ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    );
}
