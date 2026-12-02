CREATE TABLE jobs (id integer PRIMARY KEY);

CREATE FUNCTION lock_jobs() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM jobs WHERE id = 1 FOR UPDATE;
  EXECUTE E'SELECT id FROM jobs WHERE id = 2\nFOR UPDATE;\nSELECT id FROM jobs WHERE id = 3\nFOR SHARE';
  PERFORM id FROM jobs WHERE id = 4 FOR SHARE;
  CASE WHEN NEW.id = 5 THEN
    <<"direct guard">> BEGIN
      PERFORM (SELECT id FROM jobs WHERE id = 5 FOR UPDATE);
    END "direct guard";
  END CASE;
  RETURN NEW;
END;
$$;

CREATE FUNCTION "AS"() RETURNS trigger LANGUAGE plpgsql AS
'BEGIN PERFORM id FROM jobs WHERE id = 1 FOR UPDATE; '
'RETURN NEW; END;';

CREATE FUNCTION keyword_type_initializer() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  default integer;
  typed default%TYPE := (SELECT id FROM jobs WHERE id = 1 FOR UPDATE);
  ordinary integer DEFAULT (SELECT id FROM jobs WHERE id = 2 FOR SHARE);
BEGIN
  RETURN NEW;
END;
$$;

CREATE FUNCTION trigger_executes_do() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  EXECUTE $command$
    DO $inner$ BEGIN
      ASSERT (SELECT id FROM jobs WHERE id = 1 FOR UPDATE) IS NOT NULL;
      EXECUTE 'SELECT id FROM jobs WHERE id = 1 FOR SHARE';
    END $inner$;
  $command$;
  EXECUTE 'DO ''BEGIN ASSERT (SELECT id FROM jobs WHERE id = 1 FOR UPDATE) IS NOT NULL; END''';
  EXECUTE $command$ DO $nested$ BEGIN
    EXECUTE 'SELECT id FROM jobs WHERE id = 1 FOR SHARE';
  END $nested$ $command$;
  RETURN NEW;
END;
$$;

INSERT INTO jobs VALUES (1);

DO $$ BEGIN
  ASSERT (SELECT id FROM jobs WHERE id = 1 FOR UPDATE) IS NOT NULL;
END $$;

CREATE FUNCTION escape_continuation() RETURNS trigger LANGUAGE plpgsql AS
E'BEGIN\n'
'PERFORM id FROM jobs WHERE id = 1 AND length(\'x\') = 1 \x46OR UPDATE; RETURN NEW; END;';

CREATE FUNCTION unicode_quote_continuation() RETURNS trigger LANGUAGE plpgsql AS
U&'BEGIN\000A'
'RAISE NOTICE ''a''''b''; \000APERFORM id FROM jobs FOR UPDATE; RETURN NEW; END;';

CREATE FUNCTION explain_locks() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  EXECUTE 'EXPLAIN SELECT id FROM jobs FOR UPDATE';
  EXECUTE 'EXPLAIN (ANALYZE FALSE) SELECT id FROM jobs FOR UPDATE';
  EXECUTE 'EXPLAIN (ANALYZE TRUE) SELECT id FROM jobs FOR UPDATE';
  EXECUTE 'EXPLAIN ANALYZE SELECT id FROM jobs FOR SHARE';
  EXECUTE 'PREPARE explain_lock_plan AS SELECT id FROM jobs FOR UPDATE';
  RETURN NEW;
END;
$$;

CREATE FUNCTION split_unicode_escape() RETURNS trigger LANGUAGE plpgsql AS
U&'BEGIN RAISE NOTICE '''
'\00'
'41'
'''; PERFORM id FROM jobs FOR UPDATE; RETURN NEW; END;';

CREATE FUNCTION quoted_dynamic_variables() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  "elseif" text := 'SELECT id FROM jobs FOR UPDATE';
  "ELSEIF" text := 'SELECT 1';
BEGIN
  EXECUTE "elseif";
  EXECUTE "ELSEIF";
  RETURN NEW;
END;
$$;

CREATE FUNCTION nested_static_loops() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  a record;
  b record;
  c record;
BEGIN
  FOR a IN SELECT 1 LOOP
    FOR b IN SELECT id FROM jobs FOR UPDATE LOOP
      FOR c IN SELECT id FROM jobs FOR SHARE LOOP
        NULL;
      END LOOP;
    END LOOP;
  END LOOP;
  RETURN NEW;
END;
$$;

CREATE FUNCTION create_lock_views() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  CREATE VIEW plain_lock_view AS SELECT id FROM jobs FOR UPDATE;
  CREATE MATERIALIZED VIEW materialized_lock_view AS SELECT id FROM jobs FOR SHARE;
  RETURN NEW;
END;
$$;

CREATE FUNCTION escaped_byte_continuation() RETURNS trigger LANGUAGE plpgsql AS
E'BEGIN RAISE NOTICE '''
'\xC3'
'\xA9'
''';\nPERFORM id FROM jobs FOR UPDATE; RETURN NEW; END;';

CREATE FUNCTION execute_with_surrogate_pair() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  EXECUTE E'SELECT id FROM jobs /*\uD83D\uDE00*/ FOR UPDATE';
  EXECUTE E'SELECT id FROM jobs /*'
          '\uD83D\uDE00*/ FOR SHARE';
  RETURN NEW;
END;
$$;

CREATE FUNCTION multiline_dynamic_variable() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  "sql" text
    := 'SELECT id FROM jobs FOR UPDATE';
BEGIN
  EXECUTE "sql";
  "sql"
    := 'SELECT id FROM jobs FOR SHARE';
  EXECUTE "sql";
  RETURN NEW;
END;
$$;

CREATE FUNCTION keyword_qualified_cursor() RETURNS trigger LANGUAGE plpgsql AS $$
<<next>>
DECLARE
  c CURSOR FOR SELECT id FROM jobs;
  result integer;
BEGIN
  OPEN next.c;
  FETCH next.c INTO result;
  PERFORM id FROM jobs WHERE id = result FOR UPDATE;
  RETURN NEW;
END next;
$$;

CREATE FUNCTION continued_routine_locks() RETURNS trigger LANGUAGE plpgsql AS
'BEGIN PERFORM id FROM jobs FOR UPDATE; '
'PERFORM id FROM jobs FOR SHARE; RETURN NEW; END;';

CREATE FUNCTION continued_execute_locks() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  EXECUTE 'SELECT id FROM jobs FOR UPDATE; '
          'SELECT id FROM jobs FOR SHARE';
  RETURN NEW;
END;
$$;

CREATE FUNCTION values_loop_locks() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  r record;
BEGIN
  FOR r IN VALUES ((SELECT id FROM jobs WHERE id = 1 FOR UPDATE))
           ORDER BY 1 LOOP
    NULL;
  END LOOP;
  RETURN NEW;
END;
$$;

CREATE TABLE delayed_actions (id integer);
CREATE FUNCTION stores_rule_action() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  CREATE RULE later_lock AS ON UPDATE TO delayed_actions
    DO ALSO SELECT id FROM jobs FOR UPDATE;
  PERFORM id FROM jobs FOR SHARE;
  RETURN NEW;
END;
$$;

CREATE FUNCTION echo_job_id(p integer) RETURNS integer LANGUAGE sql AS $$ SELECT p $$;
CREATE FUNCTION named_argument_locks() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  c CURSOR (p integer) FOR SELECT p;
BEGIN
  RAISE NOTICE '%', echo_job_id(p := (SELECT id FROM jobs WHERE id = 1 FOR UPDATE));
  OPEN c(echo_job_id(p := (SELECT id FROM jobs WHERE id = 1 FOR SHARE)));
  CLOSE c;
  RETURN NEW;
END;
$$;

CREATE FUNCTION exists_projection_locks() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  EXECUTE 'SELECT EXISTS (SELECT (SELECT id FROM jobs WHERE id = 1 FOR UPDATE))';
  PERFORM EXISTS (SELECT 1 WHERE EXISTS (SELECT id FROM jobs WHERE id = 1 FOR SHARE));
  RAISE NOTICE '%', EXISTS (SELECT (SELECT id FROM jobs WHERE id = 1 FOR UPDATE));
  RETURN NEW;
END;
$$;

CREATE FUNCTION row_execution_locks() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  c refcursor;
  v bigint;
BEGIN
  CREATE TEMP TABLE shape_only AS SELECT id FROM jobs FOR UPDATE WITH NO DATA;
  CREATE TEMP TABLE copied_jobs AS SELECT id FROM jobs FOR UPDATE WITH DATA;
  OPEN c FOR VALUES ((SELECT id FROM jobs WHERE id = 1 FOR UPDATE));
  FETCH c INTO v;
  CLOSE c;
  ASSERT (SELECT id FROM jobs WHERE id = 1 FOR UPDATE) IS NOT NULL, E'\xC3\xA9';
  ASSERT (SELECT id FROM jobs WHERE id = 1 FOR SHARE) IS NOT NULL, E'\xC3'
                                                                 '\xA9';
  EXECUTE 'SELECT id FROM jobs LIMIT 0 FOR UPDATE';
  EXECUTE 'SELECT id FROM jobs LIMIT 1 FOR UPDATE';
  PERFORM id FROM jobs LIMIT 0 OFFSET (SELECT id FROM jobs WHERE id = 1 FOR SHARE);
  EXECUTE 'WITH changed AS (UPDATE jobs SET id = (SELECT id FROM jobs WHERE id = 1 FOR SHARE) WHERE id = 1 RETURNING id) SELECT id FROM changed LIMIT 0';
  RETURN NEW;
END;
$$;

CREATE FUNCTION parenthesized_cursor_lock() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  unused CURSOR FOR SELECT id FROM jobs WHERE id = 1 AND id IN (
    SELECT id FROM jobs FOR UPDATE
  );
  c refcursor;
  v bigint;
BEGIN
  OPEN c FOR (
    SELECT id FROM jobs WHERE id = 1 FOR UPDATE
  );
  FETCH c INTO v;
  RETURN NEW;
END;
$$;

CREATE FUNCTION qualified_assignment_locks() RETURNS trigger LANGUAGE plpgsql AS $$
<<"Outer Block">>
DECLARE
  q text := 'SELECT id FROM jobs FOR UPDATE';
BEGIN
  "Outer Block".
    q := 'SELECT id FROM jobs WHERE id = 1 FOR SHARE';
  EXECUTE q;
  q := 'SELECT 1';
  DECLARE
    q text := 'SELECT 2';
    r record;
  BEGIN
    "Outer Block".q := 'SELECT id FROM jobs WHERE id = 1 FOR UPDATE';
    EXECUTE q;
    SELECT 1 AS q INTO r;
    r.q := 2;
  END;
  EXECUTE q;
  RETURN NEW;
END;
$$;

CREATE FUNCTION keyword_cursor_locks() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  as SCROLL CURSOR FOR SELECT id FROM jobs;
  v bigint;
BEGIN
  OPEN as;
  FETCH ABSOLUTE (SELECT id FROM jobs WHERE id = 1 FOR UPDATE) FROM as INTO v;
  RETURN NEW;
END;
$$;

CREATE FUNCTION evaluated_cte_locks() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  EXECUTE 'WITH unused AS (SELECT id FROM jobs FOR UPDATE), also_unused AS (SELECT id FROM unused) SELECT 1';
  EXECUTE 'WITH scoped AS (SELECT id FROM jobs FOR UPDATE) SELECT (WITH scoped AS (SELECT 1) SELECT * FROM scoped)';
  EXECUTE 'WITH used AS (SELECT id FROM jobs FOR UPDATE) SELECT id FROM used';
  EXECUTE 'WITH skipped AS (SELECT id FROM jobs FOR UPDATE) SELECT id FROM skipped LIMIT 0';
  EXECUTE 'WITH locked AS (SELECT id FROM jobs FOR SHARE), changed AS (UPDATE jobs SET id = 1 WHERE id IN (SELECT id FROM locked) RETURNING id) SELECT id FROM changed LIMIT 0';
  PERFORM EXISTS (SELECT 1 AS one WINDOW w AS (ORDER BY (SELECT id FROM jobs LIMIT 1 FOR UPDATE)));
  RETURN NEW;
END;
$$;

CREATE FUNCTION loop_query_forms() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  reverse CURSOR FOR SELECT id FROM jobs;
  r record;
  a bigint;
  b bigint;
BEGIN
  FOR r IN reverse LOOP
    PERFORM id FROM jobs WHERE id = 1 FOR UPDATE;
  END LOOP;
  FOR r IN (
    SELECT id FROM jobs WHERE id = 1 FOR SHARE
  ) LOOP
    NULL;
  END LOOP;
  FOR a, b IN SELECT id, id FROM jobs WHERE id = 1 FOR UPDATE LOOP
    NULL;
  END LOOP;
  RETURN NEW;
END;
$$;
