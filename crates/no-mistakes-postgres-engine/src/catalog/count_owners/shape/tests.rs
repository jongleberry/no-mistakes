use super::{grouped_count, grouped_count_equivalent, increment, plain_block};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

fn counter(body: &str) -> Option<(String, String, String, String)> {
    let statements = plain_block(body)?;
    let found = increment(&statements)?;
    Some((
        found.table,
        found.counter,
        found.parent_key,
        found.source_key,
    ))
}

fn block(update: &str, tail: &str) -> String {
    format!("BEGIN {update}; {tail}; END")
}

fn grouped(sql: &str) -> Option<(String, String)> {
    let query = Parser::new(&PostgreSqlDialect {})
        .try_with_sql(sql)
        .unwrap()
        .parse_query()
        .unwrap();
    grouped_count(&query)
}

fn grouped_equivalent(sql: &str) -> Option<(String, String)> {
    let query = Parser::new(&PostgreSqlDialect {})
        .try_with_sql(sql)
        .unwrap()
        .parse_query()
        .unwrap();
    grouped_count_equivalent(&query)
}

const UPDATE: &str =
    "UPDATE public.projects SET task_count = task_count + 1 WHERE id = NEW.project_id";

#[test]
fn increment_accepts_plain_and_aliased_counters() {
    let expected = Some((
        "public.projects".to_string(),
        "task_count".to_string(),
        "id".to_string(),
        "project_id".to_string(),
    ));
    assert_eq!(counter(&block(UPDATE, "RETURN NEW")), expected);
    assert_eq!(counter(&block(UPDATE, "RETURN NULL")), expected);
    assert_eq!(
        counter(&format!("{} ;", block(UPDATE, "RETURN NEW"))),
        expected
    );
    let reversed = UPDATE.replace("id = NEW.project_id", "NEW.project_id = id");
    assert_eq!(counter(&block(&reversed, "RETURN NEW")), expected);
    let aliased = "UPDATE public.projects AS p SET task_count = p.task_count + 1 \
                   WHERE p.id = NEW.project_id";
    assert_eq!(counter(&block(aliased, "RETURN NEW")), expected);
}

#[test]
fn increment_rejects_other_statement_shapes() {
    let rejected = [
        block(UPDATE, "RETURN OLD"),
        block(UPDATE, "RETURN 1"),
        block(&UPDATE.replace("public.projects", "projects"), "RETURN NEW"),
        block(&format!("{UPDATE} RETURNING id"), "RETURN NEW"),
        block(&UPDATE.replace("WHERE", "FROM other WHERE"), "RETURN NEW"),
        block(
            &UPDATE.replace("public.projects ", "ONLY public.projects "),
            "RETURN NEW",
        ),
        block(
            &UPDATE.replace("projects ", "projects AS p(a) "),
            "RETURN NEW",
        ),
        block(
            &UPDATE.replace("projects ", "projects JOIN x ON true "),
            "RETURN NEW",
        ),
        block(&UPDATE.replace("SET ", "SET other = 1, "), "RETURN NEW"),
        block(
            &UPDATE.replace("SET task_count", "SET (a, b)"),
            "RETURN NEW",
        ),
        block(
            &UPDATE.replace("SET task_count", "SET t.task_count"),
            "RETURN NEW",
        ),
        block(&UPDATE.replace("+ 1", "- 1"), "RETURN NEW"),
        block(&UPDATE.replace("+ 1", "+ 2"), "RETURN NEW"),
        block(&UPDATE.replace("+ 1", "+ n"), "RETURN NEW"),
        block(
            &UPDATE.replace("= task_count +", "= other_count +"),
            "RETURN NEW",
        ),
        block(
            &UPDATE.replace("= task_count +", "= q.task_count +"),
            "RETURN NEW",
        ),
        block(&UPDATE.replace("= task_count +", "= 1 +"), "RETURN NEW"),
        block(&UPDATE.replace("= task_count +", "= a.b.c +"), "RETURN NEW"),
        block(
            &UPDATE.replace(" WHERE id = NEW.project_id", ""),
            "RETURN NEW",
        ),
        block(
            &UPDATE.replace("id = NEW.project_id", "id > NEW.project_id"),
            "RETURN NEW",
        ),
        block(
            &UPDATE.replace("NEW.project_id", "project_id"),
            "RETURN NEW",
        ),
        block(
            &UPDATE.replace("NEW.project_id", "OLD.project_id"),
            "RETURN NEW",
        ),
        block(&UPDATE.replace("NEW.project_id", "NEW.a.b"), "RETURN NEW"),
        block(&UPDATE.replace("id =", "1 ="), "RETURN NEW"),
        block(UPDATE, "RETURN NEW; RETURN NEW"),
        "BEGIN RETURN NEW; END".to_string(),
    ];
    for body in rejected {
        assert_eq!(counter(&body), None, "{body}");
    }
}

#[test]
fn plain_block_rejects_non_blocks() {
    for body in [
        "RETURN NEW",
        "BEGIN RETURN NEW; EXCEPTION WHEN OTHERS THEN RETURN NEW; END",
        "BEGIN RETURN NEW; END; trailing",
        "BEGIN RETURN NEW; END END",
        "BEGIN ???",
        "?",
    ] {
        assert!(plain_block(body).is_none(), "{body}");
    }
}

#[test]
fn grouped_count_accepts_unfiltered_single_key_counts() {
    let expected = Some(("public.tasks".to_string(), "project_id".to_string()));
    for sql in [
        "SELECT project_id, count(*) FROM public.tasks GROUP BY project_id",
        "SELECT COUNT(*) AS n, t.project_id AS p FROM public.tasks t GROUP BY t.project_id",
        "SELECT project_id, count(*) FROM public.tasks GROUP BY project_id ORDER BY project_id",
    ] {
        assert_eq!(grouped(sql), expected, "{sql}");
    }
}

#[test]
fn grouped_count_rejects_filtered_or_different_shapes() {
    for sql in [
        "WITH w AS (SELECT 1) SELECT project_id, count(*) FROM public.tasks GROUP BY project_id",
        "SELECT project_id, count(*) FROM public.tasks GROUP BY project_id LIMIT 1",
        "SELECT project_id, count(*) FROM public.tasks GROUP BY project_id FETCH FIRST 1 ROWS ONLY",
        "SELECT project_id, count(*) FROM public.a UNION SELECT project_id, count(*) FROM public.b",
        "SELECT project_id, count(*) FROM public.tasks WHERE done GROUP BY project_id",
        "SELECT project_id, count(*) FROM public.tasks GROUP BY project_id HAVING count(*) > 1",
        "SELECT DISTINCT project_id, count(*) FROM public.tasks GROUP BY project_id",
        "SELECT project_id, count(*) FROM public.tasks, public.other GROUP BY project_id",
        "SELECT project_id, count(*) FROM public.tasks AS t(a) GROUP BY project_id",
        "SELECT project_id, count(*) FROM public.tasks",
        "SELECT project_id, count(*) FROM public.tasks GROUP BY ALL",
        "SELECT project_id, count(*) FROM public.tasks GROUP BY project_id, other",
        "SELECT project_id, count(*) FROM public.tasks GROUP BY project_id + 1",
        "SELECT project_id, count(*) FROM public.tasks GROUP BY project_id ORDER BY count(*)",
        "SELECT project_id, count(*) FROM public.tasks GROUP BY project_id ORDER BY ALL",
        "SELECT *, count(*) FROM public.tasks GROUP BY project_id",
        "SELECT project_id, count(*), 1 FROM public.tasks GROUP BY project_id",
        "SELECT project_id FROM public.tasks GROUP BY project_id",
        "SELECT count(*) FROM public.tasks GROUP BY project_id",
        "SELECT project_id, count(id) FROM public.tasks GROUP BY project_id",
        "SELECT project_id, count(DISTINCT *) FROM public.tasks GROUP BY project_id",
        "SELECT project_id, count(*) FILTER (WHERE done) FROM public.tasks GROUP BY project_id",
        "SELECT project_id, count(*) OVER () FROM public.tasks GROUP BY project_id",
        "SELECT project_id, pg_catalog.count(*) FROM public.tasks GROUP BY project_id",
        "SELECT project_id, sum(*) FROM public.tasks GROUP BY project_id",
        "SELECT project_id, count(*) FROM generate_series(1, 2) GROUP BY project_id",
    ] {
        assert_eq!(grouped(sql), None, "{sql}");
    }
}

#[test]
fn grouped_count_equivalent_accepts_ordinals_and_pg_catalog_count() {
    let expected = Some(("public.tasks".to_string(), "project_id".to_string()));
    for sql in [
        "SELECT project_id, pg_catalog.count(*) FROM public.tasks GROUP BY project_id",
        "SELECT project_id, count(*) FROM public.tasks GROUP BY 1 ORDER BY 1",
        "SELECT project_id, pg_catalog.count(*) FROM public.tasks GROUP BY 1 ORDER BY 1",
    ] {
        assert_eq!(grouped_equivalent(sql), expected, "{sql}");
    }
    for sql in [
        "SELECT project_id, custom.count(*) FROM public.tasks GROUP BY project_id",
        "SELECT project_id, count(*) FROM public.tasks GROUP BY 2",
        "SELECT project_id, count(*) FROM public.tasks GROUP BY 0",
    ] {
        assert_eq!(grouped_equivalent(sql), None, "{sql}");
    }
}
