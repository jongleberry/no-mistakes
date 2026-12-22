fn batches() {
    /* deadlock-safe: writer serializes batches */
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    /* deadlock-safe: writer serializes batches */
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    /* deadlock-safe: writer serializes batches */
    let pair = [::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"), ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")];

    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: writer serializes batches */

    ::sqlx::query(/* deadlock-safe: writer serializes batches */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    ::sqlx::query("/* deadlock-safe: writer serializes batches */ SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    /* deadlock-safe: writer serializes batches */
    let run = || {
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    };

    /* deadlock-safe: writer serializes batches */

    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    /* deadlock-safe: writer serializes batches */
    ::sqlx::query(runtimeSql);
    ::sqlx::query(runtimeSql);

    /* deadlock-safe: writer serializes batches */
    let nested = || ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    ::sqlx::query(
        /* deadlock-safe: caller sorts keys */
        "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    let others = [::sqlx::query(/* deadlock-safe: caller sorts keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"), ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")];
}
