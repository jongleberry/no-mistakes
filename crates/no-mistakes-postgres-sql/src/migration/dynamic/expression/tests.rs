use super::extract;

/// Whether the block runs an `EXECUTE` with a text that may be another one than was read.
fn unread(body: &str) -> bool {
    let (_, blocks) = extract(&format!("DO $$ {body} $$;"));
    !blocks.is_empty()
}

#[test]
fn a_text_that_is_certain_is_read() {
    for body in [
        "BEGIN EXECUTE 'DROP INDEX a'; END",
        "BEGIN EXECUTE format('ALTER INDEX %I RENAME TO %I', r.a, r.a || '_v1'); END",
        "BEGIN EXECUTE pg_catalog.format('DROP INDEX %I', lower(r.a, 'x')) USING 1; END",
        "DECLARE s text := 'DROP INDEX a'; BEGIN EXECUTE s; END",
        "DECLARE s text; BEGIN s := 'DROP INDEX a'; IF x THEN EXECUTE s; END IF; EXECUTE s; END",
        "DECLARE s text; BEGIN FOR r IN SELECT 1 LOOP s := format('DROP INDEX %I', r.a); EXECUTE s; END LOOP; END",
        "DECLARE s text; BEGIN IF x THEN s := 'DROP INDEX a'; EXECUTE s; ELSE s := 'DROP INDEX b'; EXECUTE s; END IF; END",
        "BEGIN CASE x WHEN 1 THEN EXECUTE 'DROP INDEX a'; ELSE EXECUTE 'DROP INDEX b'; END CASE; END",
        "BEGIN GRANT EXECUTE ON FUNCTION f() TO reader; END",
        "BEGIN CREATE TRIGGER t BEFORE INSERT ON a FOR EACH ROW EXECUTE FUNCTION f(); END",
    ] {
        assert!(!unread(body), "{body}");
    }
}

#[test]
fn a_text_that_may_be_another_one_is_not() {
    for body in [
        "BEGIN EXECUTE 'DROP INDEX ' || quote_ident(r.a); END",
        "BEGIN EXECUTE format('DROP INDEX %I', r.a) || r.b; END",
        "BEGIN EXECUTE format('DROP ' || r.kind || ' %I', r.a); END",
        "BEGIN EXECUTE format(r.template, r.a); END",
        "BEGIN EXECUTE r.sql; END",
        "BEGIN EXECUTE s; END",
        "DECLARE s text; BEGIN SELECT sql INTO STRICT s FROM jobs; EXECUTE s; END",
        "DECLARE s text; BEGIN s := 'DROP INDEX a'; SELECT 1, sql INTO n, s FROM jobs; EXECUTE s; END",
        "DECLARE s text; BEGIN FOR s IN SELECT sql FROM jobs LOOP EXECUTE s; END LOOP; END",
        // One arm of a branch.
        "DECLARE s text; BEGIN IF x THEN s := 'DROP INDEX a'; ELSE s := 'DROP INDEX b'; END IF; EXECUTE s; END",
        "DECLARE s text := 'DROP INDEX a'; BEGIN IF x THEN s := 'DROP INDEX b'; END IF; EXECUTE s; END",
        "DECLARE s text; BEGIN CASE x WHEN 1 THEN s := 'DROP INDEX a'; ELSE s := 'DROP INDEX b'; END CASE; EXECUTE s; END",
        "DECLARE s text := 'DROP INDEX a'; BEGIN BEGIN s := 'DROP INDEX b'; EXCEPTION WHEN OTHERS THEN NULL; END; EXECUTE s; END",
        // The next round of the loop runs the value of this one.
        "DECLARE s text := 'DROP INDEX a'; BEGIN FOR r IN SELECT 1 LOOP EXECUTE s; s := 'DROP INDEX b'; END LOOP; END",
    ] {
        assert!(unread(body), "{body}");
    }
}
