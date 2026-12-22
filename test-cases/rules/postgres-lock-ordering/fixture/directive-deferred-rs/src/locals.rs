async fn local_waived_on_await_above() {
    let batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    /* deadlock-safe: caller sorts account ids */
    batch.fetch_all(db).await;
}

async fn local_waived_on_await_inside() {
    let batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    batch.fetch_all(/* deadlock-safe: caller sorts account ids */ db).await;
}

async fn local_waived_on_await_trailing() {
    let batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    batch.fetch_all(db).await; /* deadlock-safe: caller sorts account ids */
}

async fn local_unwaived() {
    let batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    batch.fetch_all(db).await;
}

async fn local_ordered_clean() {
    let batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) ORDER BY id FOR UPDATE");
    batch.fetch_all(db).await;
}

async fn stream_raw_waived_on_await() {
    let (r#batch) = ::sqlx::r#query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    /* deadlock-safe: stream caller sorts account ids */
    (r#batch).r#fetch(db).r#try_next().await;
}

async fn reassigned_bind_waived_on_await() {
    let mut batch;
    batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    batch = batch.r#bind(ids).r#persistent(false);
    /* deadlock-safe: caller sorts account ids */
    batch.fetch_all(db).await;
}

async fn reassigned_waiver_on_bind_only_reported() {
    let mut batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    /* deadlock-safe: intermediate bind is neither construction nor await */
    batch = batch.bind(ids);
    batch.fetch_all(db).await;
}

async fn reassigned_overwritten_waiver_on_await() {
    let mut batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    /* deadlock-safe: waives only the active query */
    batch.fetch_all(db).await;
}

async fn reassigned_branch_two_candidates_reported(use_alt: bool) {
    let mut batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    if use_alt {
        batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    }
    /* deadlock-safe: ambiguous candidate set cannot share one await waiver */
    batch.fetch_all(db).await;
}

async fn reassigned_branch_unknown_candidate_reported(use_alt: bool) {
    let mut batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    if use_alt {
        batch = external_query();
    }
    /* deadlock-safe: unknown alternative fails closed */
    batch.fetch_all(db).await;
}

async fn reassigned_branch_unknown_construction_waived(use_alt: bool) {
    /* deadlock-safe: construction waiver applies directly to this query */
    let mut batch = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    if use_alt {
        batch = external_query();
    }
    batch.fetch_all(db).await;
}

async fn pending_future_local_await_waiver_reported() {
    let pending = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db);
    /* deadlock-safe: future binding is not a method-call execution site */
    pending.await;
}

async fn pending_future_local_construction_waived() {
    /* deadlock-safe: construction statement carries the waiver */
    let pending = ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE").fetch_all(db);
    pending.await;
}
