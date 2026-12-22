async fn local_waived_on_await_above() {
    let batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    /* deadlock-safe: caller sorts item ids */
    batch.fetch_all(db).await;
}

async fn local_waived_on_await_inside() {
    let batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    batch.fetch_all(/* deadlock-safe: caller sorts item ids */ db).await;
}

async fn local_waived_on_await_trailing() {
    let batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    batch.fetch_all(db).await; /* deadlock-safe: caller sorts item ids */
}

async fn local_unwaived() {
    let batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    batch.fetch_all(db).await;
}

async fn local_ordered_clean() {
    let batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ORDER BY i.id ON CONFLICT (id) DO NOTHING");
    batch.fetch_all(db).await;
}

async fn stream_raw_waived_on_await() {
    let (r#batch) = ::sqlx::r#query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    /* deadlock-safe: stream caller sorts item ids */
    (r#batch).r#fetch(db).r#try_next().await;
}

async fn reassigned_bind_waived_on_await() {
    let mut batch;
    batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    batch = batch.r#bind(ids).r#persistent(false);
    /* deadlock-safe: caller sorts item ids */
    batch.fetch_all(db).await;
}

async fn reassigned_waiver_on_bind_only_reported() {
    let mut batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    /* deadlock-safe: intermediate bind is neither construction nor await */
    batch = batch.bind(ids);
    batch.fetch_all(db).await;
}

async fn reassigned_overwritten_waiver_on_await() {
    let mut batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    /* deadlock-safe: waives only the active query */
    batch.fetch_all(db).await;
}

async fn reassigned_branch_two_candidates_reported(use_alt: bool) {
    let mut batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    if use_alt {
        batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    }
    /* deadlock-safe: ambiguous candidate set cannot share one await waiver */
    batch.fetch_all(db).await;
}

async fn reassigned_branch_unknown_candidate_reported(use_alt: bool) {
    let mut batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    if use_alt {
        batch = external_query();
    }
    /* deadlock-safe: unknown alternative fails closed */
    batch.fetch_all(db).await;
}

async fn reassigned_branch_unknown_construction_waived(use_alt: bool) {
    /* deadlock-safe: construction waiver applies directly to this query */
    let mut batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    if use_alt {
        batch = external_query();
    }
    batch.fetch_all(db).await;
}

async fn pending_future_local_await_waiver_reported() {
    let pending = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db);
    /* deadlock-safe: future binding is not a method-call execution site */
    pending.await;
}

async fn pending_future_local_construction_waived() {
    /* deadlock-safe: construction statement carries the waiver */
    let pending = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").fetch_all(db);
    pending.await;
}
