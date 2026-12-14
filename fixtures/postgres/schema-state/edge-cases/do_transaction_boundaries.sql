CREATE TABLE loop_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE loop_default PARTITION OF loop_parent DEFAULT;

DO $$
DECLARE
  i integer := 0;
BEGIN
  LOOP
    i := i + 1;
    IF i = 2 THEN
      COMMIT;
      EXIT;
    END IF;
    CREATE TABLE loop_range PARTITION OF loop_parent
      FOR VALUES FROM (0) TO (100);
    CREATE TABLE loop_extra (id integer);
  END LOOP;
  CREATE TABLE post_loop_rolled_back (id integer);
  ROLLBACK;
END;
$$;

CREATE TABLE loop_cond_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE loop_cond_default PARTITION OF loop_cond_parent DEFAULT;

DO $$
DECLARE
  i integer := 0;
BEGIN
  LOOP
    i := i + 1;
    IF current_setting('app.commit_loop', true) = 'yes' AND i = 2 THEN
      COMMIT;
    END IF;
    IF i = 1 THEN
      CREATE TABLE loop_cond_range PARTITION OF loop_cond_parent
        FOR VALUES FROM (0) TO (100);
    END IF;
    EXIT WHEN i >= 2;
  END LOOP;
  CREATE TABLE post_cond_loop_dropped (id integer);
  ROLLBACK;
END;
$$;

CREATE TABLE drop_before_commit_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE drop_before_commit_default PARTITION OF drop_before_commit_parent DEFAULT;
CREATE TABLE drop_before_commit_range PARTITION OF drop_before_commit_parent
  FOR VALUES FROM (0) TO (100);

DO $$
BEGIN
  DROP TABLE drop_before_commit_range;
  IF current_setting('app.commit_early', true) = 'yes' THEN
    COMMIT;
  END IF;
  ROLLBACK;
END;
$$;

CREATE TABLE cond_rb_chunk_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE cond_rb_chunk_default PARTITION OF cond_rb_chunk_parent DEFAULT;
CREATE TABLE cond_rb_chunk_range PARTITION OF cond_rb_chunk_parent
  FOR VALUES FROM (0) TO (100);

DO $$
BEGIN
  DROP TABLE cond_rb_chunk_range;
  IF current_setting('app.rollback_drop', true) = 'yes' THEN
    PERFORM 1;
    ROLLBACK;
  END IF;
END;
$$;

CREATE TABLE cond_rb_inline_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE cond_rb_inline_default PARTITION OF cond_rb_inline_parent DEFAULT;
CREATE TABLE cond_rb_inline_range PARTITION OF cond_rb_inline_parent
  FOR VALUES FROM (0) TO (100);

DO $$
BEGIN
  DROP TABLE cond_rb_inline_range;
  IF current_setting('app.rollback_inline', true) = 'yes' THEN
    ROLLBACK AND CHAIN;
  END IF;
END;
$$;
