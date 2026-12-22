async fn array_above() {
    /* deadlock-safe: caller orders batch keys */
    let tasks = [
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    ];
}

async fn array_same() {
    /* deadlock-safe: caller orders batch keys */ let tasks = [
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    ];
}

async fn array_inside() {
    let tasks = [
        ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    ];
}

async fn array_after() {
    let tasks = [
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    ]; /* deadlock-safe: caller orders batch keys */
}

async fn array_gap() {
    /* deadlock-safe: caller orders batch keys */

    let tasks = [
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    ];
}

async fn array_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    let tasks = [
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"),
    ];
}
