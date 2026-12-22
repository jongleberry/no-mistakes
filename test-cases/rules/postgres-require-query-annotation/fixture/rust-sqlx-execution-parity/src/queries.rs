use sqlx::PgPool;

fn early_return_unannotated(
    use_archive: bool,
) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    if use_archive {
        return sqlx::query("SELECT id FROM archived_accounts");
    }
    sqlx::query("SELECT id FROM accounts")
}

fn early_return_annotated(
    use_archive: bool,
) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    if use_archive {
        return sqlx::query("SELECT id FROM archived_accounts");
    }
    sqlx::query("/* list_active_accounts */ SELECT id FROM accounts")
}

pub async fn run_cases(pool: &PgPool, account_id: i64, use_archive: bool) {
    let cloned_method = sqlx::query("SELECT id FROM accounts WHERE id = $1").bind(account_id);
    let _ = cloned_method.clone().fetch_all(pool).await;

    let cloned_trait = sqlx::query("SELECT id FROM accounts WHERE id = $1").bind(account_id);
    let copy = Clone::clone(&cloned_trait);
    let _ = copy.fetch_all(pool).await;

    let direct_unannotated = sqlx::query("SELECT id FROM accounts WHERE id = $1").bind(account_id);
    let _ = direct_unannotated.fetch_all(pool).await;

    let _ = early_return_unannotated(use_archive).fetch_all(pool).await;
    let _ = early_return_annotated(use_archive).fetch_all(pool).await;
    let _ = below_caller_unannotated().fetch_all(pool).await;
}

fn below_caller_unannotated(
) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    sqlx::query("SELECT id FROM accounts WHERE active = true")
}
