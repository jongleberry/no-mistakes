use super::collect::{collect_located, LocatedLocks};
use crate::parse_postgres_sql;

const LOCK: &str = "SELECT id FROM jobs WHERE id = ANY($1) FOR UPDATE";

fn located(sql: &str) -> LocatedLocks {
    let mut out = LocatedLocks::default();
    for statement in &parse_postgres_sql(sql).expect(sql) {
        collect_located(statement, &mut out, &[]);
    }
    out
}

#[test]
fn a_write_records_each_lock_once() {
    for (sql, locks) in [
        (format!("DELETE FROM jobs WHERE id IN ({LOCK})"), 1),
        (
            format!("DELETE FROM jobs USING ({LOCK}) l WHERE jobs.id = l.id"),
            1,
        ),
        (
            format!("UPDATE queues SET pending = COALESCE(({LOCK}), 0)"),
            1,
        ),
        (format!("INSERT INTO job_log (id) {LOCK}"), 1),
        (
            format!("WITH l AS ({LOCK}) DELETE FROM jobs WHERE id IN ({LOCK})"),
            2,
        ),
        ("DELETE FROM jobs WHERE id = ANY($1)".to_string(), 0),
    ] {
        let found = located(&sql);
        assert_eq!(found.locks.len(), locks, "{sql}");
        assert!(!found.unresolved, "{sql}");
    }
}

#[test]
fn a_lock_in_exists_is_unresolved_beside_a_known_lock() {
    let sql = format!("DELETE FROM jobs WHERE id IN ({LOCK}) AND NOT EXISTS ({LOCK})");
    let found = located(&sql);
    assert_eq!(found.locks.len(), 1);
    assert!(found.unresolved);
}

#[test]
fn a_plain_exists_leaves_nothing_unresolved() {
    let sql = format!("DELETE FROM jobs WHERE EXISTS (SELECT 1 FROM queues) AND id IN ({LOCK})");
    let found = located(&sql);
    assert_eq!(found.locks.len(), 1);
    assert!(!found.unresolved);
}
