async fn query_builder_sql_waived_on_construction() {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM accounts WHERE id = ANY($1)");
    builder.push(" FOR UPDATE");
    /* deadlock-safe: builder caller sorts account ids */
    let batch = ::sqlx::query(builder.sql());
    batch.fetch_all(db).await;
}

async fn query_builder_sql_waived_on_await() {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM accounts WHERE id = ANY($1)");
    builder.push(" FOR UPDATE");
    let batch = ::sqlx::query(builder.sql());
    /* deadlock-safe: builder caller sorts account ids */
    batch.fetch_all(db).await;
}

async fn query_builder_sql_unwaived() {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM accounts WHERE id = ANY($1)");
    builder.push(" FOR UPDATE");
    let batch = ::sqlx::query(builder.sql());
    batch.fetch_all(db).await;
}

async fn query_builder_build_branch_await_waiver_reported(use_builder: bool) {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let mut batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    if use_builder {
        batch = builder.build();
    }
    /* deadlock-safe: unrecognized builder.build() alternative fails closed */
    batch.fetch_all(db).await;
}

async fn query_builder_build_standalone_unconfigured() {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let built = builder.build();
    built.fetch_all(db).await;
}

async fn cloned_waived_on_construction() {
    /* deadlock-safe: caller sorts account ids */
    let batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let copy = batch.r#clone();
    copy.fetch_all(db).await;
}

async fn cloned_waived_on_await() {
    let batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let copy = batch.clone();
    /* deadlock-safe: caller sorts account ids */
    copy.fetch_all(db).await;
}

async fn ufcs_clone_waived_on_await() {
    let batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let copy = ::std::clone::Clone::clone((&batch));
    /* deadlock-safe: caller sorts account ids */
    copy.fetch_all(db).await;
}

async fn cloned_waiver_on_clone_stmt_reported() {
    let batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    /* deadlock-safe: clone statement is neither construction nor await */
    let copy = batch.clone();
    copy.fetch_all(db).await;
}

async fn cloned_awaited_twice_one_unwaived_reported() {
    let batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let copy = batch.clone();
    /* deadlock-safe: first run sorts account ids */
    copy.fetch_all(db).await;
    batch.fetch_all(db).await;
}

async fn cloned_awaited_twice_both_waived() {
    let batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    let copy = batch.clone();
    /* deadlock-safe: first run sorts account ids */
    copy.fetch_all(db).await;
    /* deadlock-safe: second run sorts account ids */
    batch.fetch_all(db).await;
}
