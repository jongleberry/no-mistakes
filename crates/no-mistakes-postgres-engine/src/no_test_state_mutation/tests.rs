use super::*;

#[test]
fn pg_sleep_requires_the_builtin_name() {
    assert!(is_pg_sleep(&["pg_sleep".into()]));
    assert!(is_pg_sleep(&["pg_catalog".into(), "pg_sleep".into(),]));
    assert!(!is_pg_sleep(&["PG_SLEEP".into()]));
    assert!(!is_pg_sleep(&["custom".into(), "pg_sleep".into(),]));
}
