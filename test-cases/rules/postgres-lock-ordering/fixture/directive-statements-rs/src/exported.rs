pub async fn exported_above() {
    /* deadlock-safe: caller orders batch keys */
    let batch =
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

pub async fn exported_same() {
    /* deadlock-safe: caller orders batch keys */ let batch =
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

pub async fn exported_inside() {
    let batch =
        ::sqlx::query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

pub async fn exported_after() {
    let batch =
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: caller orders batch keys */
}

pub async fn exported_gap() {
    /* deadlock-safe: caller orders batch keys */

    let batch =
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

pub async fn exported_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    let batch =
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}
