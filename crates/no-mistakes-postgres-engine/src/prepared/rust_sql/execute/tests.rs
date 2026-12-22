use crate::prepared::rust_sql::calls;
use crate::EmbeddedSqlCall;

#[test]
fn helper_calls_carry_the_callers_transaction_and_binding() {
    let source = r#"
        fn load_item(id: &i64) -> impl Sized {
            sqlx::query("/* load_item */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id)
        }
        fn save_item(id: &i64) -> impl Sized {
            sqlx::query("/* save_item */ UPDATE items SET value = 1 WHERE id = $1").bind(id)
        }
        async fn same(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
            let tx = pool.begin().await?;
            let same_id = &id;
            load_item(&same_id).fetch_one(&mut *tx).await?;
            save_item(&same_id).execute(&mut *tx).await?;
            Ok(())
        }
        async fn other(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
            let first = pool.begin().await?;
            let second = pool.begin().await?;
            sqlx::query("SELECT id FROM other_items WHERE id = $1 FOR UPDATE").bind(&id).fetch_one(&mut *first).await?;
            sqlx::query("UPDATE other_items SET value = 1 WHERE id = $1").bind(&id).execute(&mut *second).await?;
            Ok(())
        }
    "#;
    let parsed = calls(source).unwrap();
    let lock = call(source, "load_item", &parsed);
    let write = call(source, "save_item", &parsed);
    assert!(
        lock.execution_awaited && write.execution_awaited,
        "{lock:?} {write:?}"
    );
    assert_eq!(lock.transaction_id, write.transaction_id);
    assert_eq!(lock.bound_parameters, write.bound_parameters);
    let other_lock = call(source, "other_items", &parsed);
    let other_write = call(source, "UPDATE other_items", &parsed);
    assert_ne!(other_lock.transaction_id, other_write.transaction_id);
}

fn call<'a>(source: &str, needle: &str, calls: &'a [EmbeddedSqlCall]) -> &'a EmbeddedSqlCall {
    calls
        .iter()
        .find(|call| {
            call.sql_text
                .as_deref()
                .is_some_and(|sql| sql.contains(needle))
        })
        .unwrap_or_else(|| panic!("missing {needle} in {source}"))
}

#[test]
fn awaited_begin_shares_one_transaction_and_binding() {
    let source = r#"
        async fn same(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
            let tx = pool.begin().await?;
            let tx2 = &mut *tx;
            sqlx::query("SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(&id).fetch_one(&mut *tx2).await?;
            sqlx::query("UPDATE items SET value = 1 WHERE id = $1").bind(&id).execute(&mut *tx).await?;
            Ok(())
        }
    "#;
    let parsed = calls(source).unwrap();
    let lock = call(source, "FOR UPDATE", &parsed);
    let write = call(source, "UPDATE items", &parsed);
    assert!(lock.execution_awaited && write.execution_awaited);
    assert!(lock.execution_unconditional && write.execution_unconditional);
    assert_eq!(lock.transaction_id, write.transaction_id);
    assert!(lock.executor_transaction_known);
    assert_eq!(lock.bound_parameters, write.bound_parameters);
    assert!(lock.bound_parameters.first().unwrap().is_some());
}

#[test]
fn pool_borrowed_closed_and_unawaited_queries_stay_unproven() {
    let source = r#"
        fn load_item(id: &i64) -> impl Sized {
            sqlx::query("SELECT id FROM helper_items WHERE id = $1 FOR UPDATE").bind(id)
        }
        async fn cases(pool: sqlx::PgPool, conn: &mut sqlx::PgConnection, id: i64) -> Result<(), sqlx::Error> {
            let tx = pool.begin().await?;
            sqlx::query("SELECT id FROM pool_items WHERE id = $1 FOR UPDATE").bind(&id).fetch_one(&pool).await?;
            sqlx::query("SELECT id FROM conn_items WHERE id = $1 FOR UPDATE").bind(&id).fetch_one(&mut *conn).await?;
            let _builder = load_item(&id);
            tx.commit().await?;
            sqlx::query("SELECT id FROM committed_items WHERE id = $1 FOR UPDATE").bind(&id).fetch_one(&mut *tx).await?;
            Ok(())
        }
        async fn borrowed(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, id: i64) -> Result<(), sqlx::Error> {
            sqlx::query("SELECT id FROM borrowed_items WHERE id = $1 FOR UPDATE").bind(&id).fetch_one(&mut *tx).await?;
            sqlx::query("UPDATE borrowed_items SET value = 1 WHERE id = $1").bind(&id).execute(&mut *tx).await?;
            Ok(())
        }
    "#;
    let parsed = calls(source).unwrap();
    let pool = call(source, "pool_items", &parsed);
    let conn = call(source, "conn_items", &parsed);
    let helper = call(source, "helper_items", &parsed);
    let committed = call(source, "committed_items", &parsed);
    let borrowed = call(source, "borrowed_items", &parsed);
    assert!(
        pool.execution_awaited && pool.transaction_id.is_none() && !pool.executor_transaction_known
    );
    assert!(
        conn.execution_awaited
            && conn.caller_transaction_id.is_none()
            && !conn.executor_transaction_known
    );
    assert!(!helper.execution_awaited && helper.transaction_id.is_none());
    assert!(
        committed.execution_awaited
            && committed.transaction_id.is_none()
            && !committed.executor_transaction_known
    );
    assert!(borrowed.caller_transaction_id.is_some() && !borrowed.executor_transaction_known);
    assert_eq!(borrowed.transaction_id, None);
}

#[test]
fn early_return_drop_and_a_second_await_do_not_keep_a_proof() {
    let source = r#"
        async fn early(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
            let tx = pool.begin().await?;
            sqlx::query("SELECT id FROM early_items WHERE id = $1 FOR UPDATE").bind(&id).fetch_one(&mut *tx).await?;
            return Ok(());
            sqlx::query("UPDATE early_items SET value = 1 WHERE id = $1").bind(&id).execute(&mut *tx).await?;
        }
        async fn dropped(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
            let tx = pool.begin().await?;
            let tx2 = &mut *tx;
            drop(tx);
            sqlx::query("SELECT id FROM dropped_items WHERE id = $1 FOR UPDATE").bind(&id).fetch_one(&mut *tx2).await?;
            Ok(())
        }
        async fn twice(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
            let tx = pool.begin().await?;
            let q = sqlx::query("SELECT id FROM twice_items WHERE id = $1 FOR UPDATE").bind(&id);
            q.fetch_one(&mut *tx).await?;
            q.fetch_one(&mut *tx).await?;
            Ok(())
        }
    "#;
    let parsed = calls(source).unwrap();
    let early_lock = call(source, "early_items", &parsed);
    let early_write = call(source, "UPDATE early_items", &parsed);
    let dropped = call(source, "dropped_items", &parsed);
    let twice = call(source, "twice_items", &parsed);
    assert!(early_lock.transaction_id.is_some());
    assert!(!early_write.execution_awaited && early_write.transaction_id.is_none());
    assert!(dropped.transaction_id.is_none() && !dropped.executor_transaction_known);
    assert!(twice.execution_awaited && twice.transaction_id.is_none());
    assert!(!twice.execution_unconditional && twice.bound_parameters.is_empty());
}

#[test]
fn branches_and_nested_items_do_not_keep_a_straight_line_proof() {
    let source = r#"
        mod inner {
            async fn hidden(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
                let tx = pool.begin().await?;
                if id == 1 {
                    sqlx::query("SELECT id FROM branch_items WHERE id = $1 FOR UPDATE").bind(&id).fetch_one(&mut *tx).await?;
                }
                loop {
                    sqlx::query("UPDATE loop_items SET value = 1 WHERE id = $1").bind(&id).execute(&mut *tx).await?;
                    break;
                }
                Ok(())
            }
        }
        struct Marker;
        impl Marker {
            async fn method(self, pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
                let mut tx = pool.begin().await?;
                match id {
                    1 => {
                        sqlx::query("SELECT id FROM match_items WHERE id = $1 FOR UPDATE").bind(&id).fetch_one(&mut *tx).await?;
                    }
                    _ => {}
                }
                for _step in 0..1 {
                    sqlx::query("UPDATE for_items SET value = 1 WHERE id = $1").bind(&id).execute(&mut *tx).await?;
                }
                while false {
                    sqlx::query("UPDATE while_items SET value = 1 WHERE id = $1").bind(&id).execute(&mut *tx).await?;
                }
                let _later = || {
                    sqlx::query("SELECT id FROM closure_items WHERE id = $1").bind(&id).fetch_one(&mut *tx).await
                };
                tx = pool.begin().await?;
                Ok(())
            }
        }
        trait Marked {
            async fn trait_method(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
                let tx = pool.begin().await?;
                sqlx::query("SELECT id FROM trait_items WHERE id = $1 FOR UPDATE").bind(&id).fetch_one(&mut *tx).await?;
                Ok(())
            }
        }
    "#;
    let parsed = calls(source).unwrap();
    let branch = call(source, "branch_items", &parsed);
    let nested = call(source, "loop_items", &parsed);
    let matched = call(source, "match_items", &parsed);
    let repeated = call(source, "for_items", &parsed);
    let spinning = call(source, "while_items", &parsed);
    let closed = call(source, "closure_items", &parsed);
    let trait_lock = call(source, "trait_items", &parsed);
    assert!(branch.execution_awaited && !branch.execution_unconditional);
    assert!(nested.execution_awaited && !nested.execution_unconditional);
    assert!(matched.execution_awaited && !matched.execution_unconditional);
    assert!(repeated.execution_awaited && !repeated.execution_unconditional);
    assert!(spinning.execution_awaited && !spinning.execution_unconditional);
    assert!(closed.execution_awaited && !closed.execution_unconditional);
    assert!(trait_lock.execution_awaited && trait_lock.execution_unconditional);
    assert!(trait_lock.executor_transaction_known);
}

#[test]
fn edges_keep_a_proof_only_for_a_resolved_awaited_executor() {
    let source = r#"
        mod declared;
        fn takes_self(self) -> impl Sized {
            sqlx::query("SELECT id FROM self_items")
        }
        fn fixed(id: i64) -> impl Sized {
            sqlx::query("SELECT id FROM fixed_items WHERE id = $1").bind(1).bind((id))
        }
        fn macro_helper() -> impl Sized {
            sqlx::query_unchecked!("SELECT id FROM macro_helper_items")
        }
        async fn shadow_helper(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
            let fixed = 1;
            fixed(id).fetch_one(&pool).await?;
            let _ = fixed;
            Ok(())
        }
        async fn unresolved_macro(pool: sqlx::PgPool) -> Result<(), sqlx::Error> {
            let sqlx = 1;
            let _ = sqlx;
            sqlx::query!("SELECT id FROM unresolved_macro").fetch_one(&pool).await?;
            Ok(())
        }
        async fn shadow_sqlx(pool: sqlx::PgPool) -> Result<(), sqlx::Error> {
            let sqlx = 1;
            let _ = sqlx;
            sqlx::query("SELECT id FROM shadow_sqlx").fetch_one(&pool).await?;
            Ok(())
        }
        trait Empty {
            async fn no_body();
        }
        async fn edges(
            pool: &(sqlx::PgPool),
            conn: &mut sqlx::PgConnection,
            (left, right): (i64, i64),
            cb: fn(i64),
        ) -> Result<(), sqlx::Error> {
            let typed: i64 = left;
            let &copied = &right;
            let (pair_left, pair_right) = (typed, copied);
            let mut slot = pair_left;
            let mut pair_slot = (typed, copied);
            let tx = pool.begin().await?;
            let other = conn.begin().await?;
            sqlx::query("SELECT id FROM lit_items WHERE id = $1")
                .bind(1)
                .bind("a")
                .bind(true)
                .bind(pair_left + pair_right)
                .fetch_one(&mut *tx)
                .await?;
            (sqlx::query("SELECT id FROM paren_items WHERE id = $1").bind((typed)))
                .fetch_one(&mut *tx)
                .await?;
            (sqlx::query("SELECT id FROM tried_items").fetch_one(&mut *tx)?).await;
            sqlx::query!("SELECT id FROM macro_items WHERE id = $1", typed)
                .fetch_one(&mut *tx)
                .await?;
            sqlx::query_as!(i64, "SELECT id FROM as_items").fetch_optional(&mut *tx).await?;
            sqlx::query_scalar!("SELECT id FROM scalar_items").fetch_one(&mut *tx).await?;
            sqlx::query_unchecked!("SELECT id FROM unchecked_items", typed)
                .execute(&mut *tx)
                .await?;
            format!("SELECT id FROM format_items").fetch_one(&mut *tx).await?;
            let pending = sqlx::query("SELECT id FROM pending_items").fetch_one(&mut *tx);
            pending.await?;
            (typed + 1).fetch_one(&mut *tx).await?;
            tx.fetch_all(&pool).await?;
            sqlx::query("SELECT id FROM pool_bind").bind(&pool).fetch_one(&mut *tx).await?;
            sqlx::query("SELECT id FROM call_exec").fetch_one(pool.begin()).await?;
            fixed(typed).fetch_one(&mut *tx).await?;
            macro_helper().execute(&mut *tx).await?;
            let _odd = typed.bind(1);
            drop(other);
            std::mem::drop(&tx);
            id_rollback(typed).await?;
            (tx.commit()?).await?;
            let next = tx;
            next = pool.begin().await?;
            alias = pool.begin().await?;
            slot = typed;
            pair_slot.0 = typed;
            sqlx::pool = typed;
            let missed = typed.begin().await?;
            let stored = sqlx::query("SELECT id FROM stored_items WHERE id = $1").bind(&typed);
            stored.fetch_one(&mut *next).await?;
            let _ = (cb, missed, pair_right, copied, alias, slot);
            Ok(())
        }
        async fn id_rollback(id: i64) -> Result<(), sqlx::Error> {
            id.rollback().await?;
            Ok(())
        }
    "#;
    let parsed = calls(source).expect("synthetic edges should parse");
    let literal = call(source, "lit_items", &parsed);
    let parenthesized = call(source, "paren_items", &parsed);
    let macro_query = call(source, "macro_items", &parsed);
    let fixed = call(source, "fixed_items", &parsed);
    let unchecked = call(source, "macro_helper_items", &parsed);
    let stored = call(source, "stored_items", &parsed);
    assert!(literal.execution_awaited && literal.executor_transaction_known);
    assert_eq!(
        literal.bound_parameters,
        [
            Some("literal:1".to_string()),
            Some("literal:a".to_string()),
            Some("literal:true".to_string()),
            None,
        ]
    );
    assert!(parenthesized.execution_awaited && parenthesized.transaction_id.is_some());
    assert!(macro_query.execution_awaited && macro_query.executor_transaction_known);
    assert!(fixed.execution_awaited && fixed.bound_parameters.first().unwrap().is_none());
    assert!(unchecked.execution_awaited);
    assert!(stored.execution_awaited && stored.executor_transaction_known);
    assert!(!call(source, "self_items", &parsed).execution_awaited);
    assert!(!parsed.iter().any(|call| call
        .sql_text
        .as_deref()
        .is_some_and(|sql| sql.contains("shadow_sqlx"))));
}

#[test]
fn uncertain_control_flow_does_not_clear_a_lock_or_hide_an_execution() {
    use super::super::{bindings::Bindings, collector::Collector};
    use syn::visit::Visit;
    let source = include_str!("../../../../../../fixtures/postgres/sqlx-execution/control.rs");
    let file = syn::parse_file(source).unwrap();
    let mut collector = Collector {
        bindings: Bindings::collect(&file.items),
        locals: Vec::new(),
        calls: Vec::new(),
    };
    collector.visit_file(&file);
    let mut parsed = collector.calls;
    super::attach(&file, &mut parsed);
    for table in ["left_items", "right_items"] {
        let query = call(source, table, &parsed);
        assert!(query.execution_awaited && !query.execution_unconditional);
        assert_eq!(query.bound_parameters, [None]);
    }
    for table in [
        "optional_items",
        "initial_items",
        "and_items",
        "or_items",
        "guard_items",
    ] {
        let query = call(source, table, &parsed);
        assert!(
            query.execution_awaited && !query.execution_unconditional,
            "{table}"
        );
    }
    let switch_lock = call(source, "switch_items", &parsed);
    let switch_write = call(source, "UPDATE switch_items", &parsed);
    assert!(switch_lock.execution_awaited && switch_write.execution_awaited);
    assert!(switch_lock.executor_transaction_known);
    assert!(switch_write.transaction_id.is_none());
    let both_lock = call(source, "both_items", &parsed);
    let both_write = call(source, "UPDATE both_items", &parsed);
    assert_eq!(both_lock.transaction_id, both_write.transaction_id);
    assert!(both_lock.execution_unconditional && both_write.execution_unconditional);
    let cancel_lock = call(source, "cancel_items", &parsed);
    let cancel_write = call(source, "UPDATE cancel_items", &parsed);
    assert_eq!(cancel_lock.transaction_id, cancel_write.transaction_id);
    assert!(cancel_lock.execution_unconditional && !cancel_write.execution_unconditional);
    let pending_write = call(source, "UPDATE pending_items", &parsed);
    assert!(pending_write.execution_awaited && !pending_write.execution_unconditional);
    let bump_lock = call(source, "bump_items", &parsed);
    let bump_write = call(source, "UPDATE bump_items", &parsed);
    assert_ne!(bump_lock.bound_parameters, bump_write.bound_parameters);
    let shadow_lock = call(source, "FROM shadow_items", &parsed);
    let shadow_write = call(source, "UPDATE shadow_items", &parsed);
    assert!(shadow_lock.bound_parameters.first().unwrap().is_some());
    assert!(shadow_write.bound_parameters.first().unwrap().is_none());
    let repeat = call(source, "repeat_items", &parsed);
    assert!(repeat.execution_awaited && repeat.transaction_id.is_none());
    let match_lock = call(source, "FROM match_items", &parsed);
    let match_write = call(source, "UPDATE match_items", &parsed);
    assert!(match_lock.bound_parameters.first().unwrap().is_some());
    assert!(match_write.bound_parameters.first().unwrap().is_none());
    let cond_lock = call(source, "FROM cond_items", &parsed);
    let cond_write = call(source, "UPDATE cond_items", &parsed);
    assert_ne!(cond_lock.bound_parameters, cond_write.bound_parameters);
    assert!(cond_write.bound_parameters.first().unwrap().is_some());
    let scrutinee_lock = call(source, "FROM scrutinee_items", &parsed);
    let scrutinee_write = call(source, "UPDATE scrutinee_items", &parsed);
    assert_ne!(
        scrutinee_lock.bound_parameters,
        scrutinee_write.bound_parameters
    );
    assert!(scrutinee_write.bound_parameters.first().unwrap().is_some());
    let branch = call(source, "branch_items", &parsed);
    assert!(branch.execution_awaited);
    assert!(branch.bound_parameters.first().unwrap().is_none());
    let inner_lock = call(source, "FROM inner_items", &parsed);
    let inner_write = call(source, "UPDATE inner_items", &parsed);
    // The shadowed local keeps a binding identity of its own, distinct from
    // the parameter the lock bound.
    assert!(inner_lock.bound_parameters.first().unwrap().is_some());
    assert!(inner_write.bound_parameters.first().unwrap().is_some());
    assert_ne!(inner_lock.bound_parameters, inner_write.bound_parameters);
}


#[test]
fn the_same_local_bound_twice_has_equal_bound_parameters_for_each_initializer_kind() {
    // Handle::Text keeps the binding identity main's Handle::Value had, so a
    // local composed any of these ways binds with one identity per binding.
    for (name, initializer) in [
        ("format", r#"let local = format!("{}", value);"#),
        ("vec", r#"let local = vec![value];"#),
        ("literal", r#"let local = "lit".to_owned();"#),
        ("concat", r#"let local = value.to_owned() + "!";"#),
        ("match", r#"let local = match flag { true => "a", false => "b" };"#),
    ] {
        let source = format!(
            r#"
            async fn run(pool: sqlx::PgPool, value: &str, flag: bool) -> Result<(), sqlx::Error> {{
                {initializer}
                sqlx::query("SELECT id FROM items WHERE a = $1 AND b = $2")
                    .bind(&local)
                    .bind(&local)
                    .fetch_one(&pool)
                    .await?;
                Ok(())
            }}
            "#
        );
        let parsed = calls(&source).unwrap();
        let found = call(&source, "FROM items", &parsed);
        let parameters = &found.bound_parameters;
        assert_eq!(parameters.len(), 2, "{name}: {parameters:?}");
        assert!(
            parameters[0].is_some() && parameters[0] == parameters[1],
            "{name}: the same local binds with equal identities: {parameters:?}"
        );
    }
}

#[test]
fn origin_and_candidate_work_scales_with_executions() {
    use super::super::{bindings::Bindings, collector::Collector};
    use syn::visit::Visit;
    fn measure(source: &str, count: usize) -> usize {
        let file = syn::parse_file(source).unwrap();
        let mut collector = Collector {
            bindings: Bindings::collect(&file.items),
            locals: Vec::new(),
            calls: Vec::new(),
        };
        collector.visit_file(&file);
        let calls = &mut collector.calls;
        let work = super::attach(&file, calls).work;
        assert_eq!(calls.len(), count);
        for (i, call) in calls.iter().enumerate() {
            let known = i < count / 2;
            assert!(call.execution_awaited);
            assert_eq!(call.transaction_id.is_some(), known);
            assert_eq!(call.candidate_transactions.len(), if known { 0 } else { 2 });
            assert_eq!(call.executor_transaction_known, known);
            assert_eq!(call.execution_unconditional, known);
        }
        work
    }
    let hundred = include_str!("../../../../../../fixtures/rust-sqlx-origins/100.rs");
    let two_hundred = include_str!("../../../../../../fixtures/rust-sqlx-origins/200.rs");
    let small = measure(hundred, 100);
    let large = measure(two_hundred, 200);
    assert_eq!(small, 100);
    assert_eq!(large, 2 * small);
}

#[test]
fn helper_mutations_break_row_identity_and_only_polled_streams_execute() {
    let helpers = calls(include_str!(
        "../../../../../../test-cases/rules/postgres-lock-written-rows-only/fixture/rust-sqlx-followups/src/helpers.rs"
    )).unwrap();
    assert_eq!(helpers.len(), 8);
    for (i, [write, lock]) in helpers.as_chunks::<2>().0.iter().enumerate() {
        assert!(write.execution_awaited && lock.execution_awaited);
        assert_eq!(write.transaction_id, lock.transaction_id);
        assert_eq!(write.bound_parameters == lock.bound_parameters, i == 3);
    }
    let builders = calls(include_str!(
        "../../../../../../test-cases/rules/postgres-lock-written-rows-only/fixture/rust-sqlx-followups/src/builders.rs"
    )).unwrap();
    assert_eq!(
        builders
            .iter()
            .map(|call| call.execution_awaited)
            .collect::<Vec<_>>(),
        [true, true, true, true, false, false]
    );
}

#[test]
fn builder_arguments_only_invalidate_later_binds() {
    let source = include_str!("../../../../../../fixtures/rust-sqlx-origins/order.rs");
    let parsed = calls(source).unwrap();
    assert!(parsed.iter().all(|call| call.execution_awaited));
    let [tuple, later, earlier, indexed, patterns @ .., lock, direct] = parsed.as_slice() else {
        panic!()
    };
    assert_eq!(patterns.len(), 6);
    assert!(patterns.iter().all(|call| call.bound_parameters == [None]));
    assert!(lock.bound_parameters[0].is_some());
    assert_eq!(tuple.bound_parameters, [None]);
    assert_eq!(later.bound_parameters[0], lock.bound_parameters[0]);
    assert_eq!(earlier.bound_parameters, [None, None]);
    assert_eq!(indexed.bound_parameters[1], lock.bound_parameters[0]);
    assert_eq!(direct.bound_parameters, [None]);
}
