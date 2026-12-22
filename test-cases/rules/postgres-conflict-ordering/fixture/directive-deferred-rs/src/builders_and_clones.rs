async fn query_builder_sql_waived_on_construction() {
    let mut builder = ::sqlx::QueryBuilder::new("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id)");
    builder.push(" ON CONFLICT (id) DO NOTHING");
    /* deadlock-safe: builder caller sorts item ids */
    let batch = ::sqlx::query(builder.sql());
    batch.fetch_all(db).await;
}

async fn query_builder_sql_waived_on_await() {
    let mut builder = ::sqlx::QueryBuilder::new("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id)");
    builder.push(" ON CONFLICT (id) DO NOTHING");
    let batch = ::sqlx::query(builder.sql());
    /* deadlock-safe: builder caller sorts item ids */
    batch.fetch_all(db).await;
}

async fn query_builder_sql_unwaived() {
    let mut builder = ::sqlx::QueryBuilder::new("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id)");
    builder.push(" ON CONFLICT (id) DO NOTHING");
    let batch = ::sqlx::query(builder.sql());
    batch.fetch_all(db).await;
}

async fn query_builder_build_branch_await_waiver_reported(use_builder: bool) {
    let mut builder = ::sqlx::QueryBuilder::new("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let mut batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    if use_builder {
        batch = builder.build();
    }
    /* deadlock-safe: unrecognized builder.build() alternative fails closed */
    batch.fetch_all(db).await;
}

async fn query_builder_build_standalone_unconfigured() {
    let mut builder = ::sqlx::QueryBuilder::new("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let built = builder.build();
    built.fetch_all(db).await;
}

async fn cloned_waived_on_construction() {
    /* deadlock-safe: caller sorts item ids */
    let batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let copy = batch.r#clone();
    copy.fetch_all(db).await;
}

async fn cloned_waived_on_await() {
    let batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let copy = batch.clone();
    /* deadlock-safe: caller sorts item ids */
    copy.fetch_all(db).await;
}

async fn ufcs_clone_waived_on_await() {
    let batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let copy = ::std::clone::Clone::clone((&batch));
    /* deadlock-safe: caller sorts item ids */
    copy.fetch_all(db).await;
}

async fn cloned_waiver_on_clone_stmt_reported() {
    let batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    /* deadlock-safe: clone statement is neither construction nor await */
    let copy = batch.clone();
    copy.fetch_all(db).await;
}

async fn cloned_awaited_twice_one_unwaived_reported() {
    let batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let copy = batch.clone();
    /* deadlock-safe: first run sorts item ids */
    copy.fetch_all(db).await;
    batch.fetch_all(db).await;
}

async fn cloned_awaited_twice_both_waived() {
    let batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let copy = batch.clone();
    /* deadlock-safe: first run sorts item ids */
    copy.fetch_all(db).await;
    /* deadlock-safe: second run sorts item ids */
    batch.fetch_all(db).await;
}
