fn decorated() {
    /* deadlock-safe: caller orders batch keys */
    #[allow(unused_variables)]
    let rows = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

fn submit() {
    schedule(|| {
        /* deadlock-safe: caller orders batch keys */
        ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    });
}

async fn separate_reasons() {
    /* deadlock-safe: caller orders batch keys */
    ::sqlx::query_with("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE", arguments_for(::sqlx::query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_one(db).await));
}
