fn helper_waived_inside() -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    /* deadlock-safe: helper callers pass sorted item ids */
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
}

fn helper_for_caller_waiver() -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
}

/* deadlock-safe: comment outside fn boundary must not enter helper */
fn helper_unwaived() -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
}

fn helper_shared() -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
}

fn helper_multi_return(use_alt: bool) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    if use_alt {
        return ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    }
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
}

async fn run_helpers(use_alt: bool) {
    helper_waived_inside().fetch_all(db).await;
    /* deadlock-safe: caller sorts item ids */
    helper_for_caller_waiver().fetch_all(db).await;
    helper_unwaived().fetch_all(db).await;
    let from_below = helper_defined_below(1);
    /* deadlock-safe: caller sorts item ids */
    from_below.fetch_all(db).await;
    /* deadlock-safe: first caller sorts item ids */
    helper_shared().fetch_all(db).await;
    helper_shared().fetch_all(db).await;
    /* deadlock-safe: multi-return helper has two candidates */
    helper_multi_return(use_alt).fetch_all(db).await;
}

fn helper_defined_below((id): i64) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    batch = batch.bind(id);
    return batch;
}

struct ItemRepo;

impl ItemRepo {
    /* deadlock-safe: comment outside impl fn boundary must not enter method */
    fn method_query() -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    }

    fn method_query_waived() -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
        /* deadlock-safe: method guarantees sorted ids */
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    }

    async fn run_methods() {
        /* deadlock-safe: qualified method helper is unrecognized at await */
        Self::method_query().fetch_all(db).await;
        Self::method_query_waived().fetch_all(db).await;
    }
}

async fn passed_to_function_cases() {
    /* deadlock-safe: construction waiver covers forwarded query */
    let waived_batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    dispatch_batch(db, waived_batch).await;

    let reported_batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    /* deadlock-safe: dispatch_batch is not a proven SQLx execution await */
    dispatch_batch(db, reported_batch).await;

    let escaped_batch = ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    let local_copy = escaped_batch.clone();
    /* deadlock-safe: local execution is waived, but original escapes */
    local_copy.fetch_all(db).await;
    dispatch_batch(db, escaped_batch).await;
}

pub fn pub_helper_caller_waived() -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
}

pub(crate) fn pub_crate_helper_caller_waived() -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
}

pub fn pub_helper_construction_waived() -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    /* deadlock-safe: public helper documents caller ordering contract */
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
}

fn private_twin_caller_waived() -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
}

mod scoped_helpers {
    pub(super) fn pub_super_helper_caller_waived() -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
        ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    }

    async fn run_scoped() {
        /* deadlock-safe: local caller sorts keys, but pub(super) escapes module */
        pub_super_helper_caller_waived().fetch_all(db).await;
    }
}

async fn run_visibility_cases() {
    /* deadlock-safe: local caller sorts keys, but pub fn escapes crate */
    pub_helper_caller_waived().fetch_all(db).await;
    /* deadlock-safe: local caller sorts keys, but pub(crate) fn escapes file */
    pub_crate_helper_caller_waived().fetch_all(db).await;
    pub_helper_construction_waived().fetch_all(db).await;
    /* deadlock-safe: private helper has a single waived caller */
    private_twin_caller_waived().fetch_all(db).await;
}
