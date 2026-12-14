CREATE TABLE public.exit_only_parent (id integer) PARTITION BY RANGE (id);

DO $$
BEGIN
  LOOP
    COMMIT;
    CREATE TABLE public.p_exit PARTITION OF public.exit_only_parent
      FOR VALUES FROM (0) TO (100);
    EXIT;
  END LOOP;
  ROLLBACK;
END;
$$;

CREATE TABLE public.loop_part_parent (id integer) PARTITION BY RANGE (id);

DO $$
BEGIN
  LOOP
    COMMIT;
    CREATE TABLE public.p_continue PARTITION OF public.loop_part_parent
      FOR VALUES FROM (100) TO (200);
    CONTINUE;
  END LOOP;
  ROLLBACK;
END;
$$;

DO $$
BEGIN
  LOOP
    COMMIT;
    CREATE TABLE public.p_cond_continue_exit PARTITION OF public.loop_part_parent
      FOR VALUES FROM (200) TO (300);
    IF current_setting('app.retry', true) = 'yes' THEN
      CONTINUE;
    END IF;
    EXIT;
  END LOOP;
  ROLLBACK;
END;
$$;

DO $$
BEGIN
  LOOP
    COMMIT;
    CREATE TABLE public.p_exception_bypass_exit PARTITION OF public.loop_part_parent
      FOR VALUES FROM (300) TO (400);
    BEGIN
      IF current_setting('app.fail_first', true) = 'yes' THEN
        RAISE EXCEPTION 'retry';
      END IF;
      EXIT;
    EXCEPTION WHEN raise_exception THEN
      NULL;
    END;
  END LOOP;
  ROLLBACK;
END;
$$;

DO $$
BEGIN
  LOOP
    COMMIT;
    CREATE TABLE public.p_sibling_handler_after_exit PARTITION OF public.exit_only_parent
      FOR VALUES FROM (100) TO (200);
    BEGIN
      PERFORM 1;
      EXIT;
    END;
    BEGIN
      IF current_setting('app.retry', true) = 'yes' THEN
        RAISE EXCEPTION 'retry';
      END IF;
    EXCEPTION WHEN raise_exception THEN
      NULL;
    END;
  END LOOP;
  ROLLBACK;
END;
$$;

CREATE TABLE public.handler_parent (id integer) PARTITION BY RANGE (id);

DO $$
BEGIN
  <<done_unreachable>>
  BEGIN
    EXIT done_unreachable;
  EXCEPTION WHEN raise_exception THEN
    CREATE TABLE public.p_handler_unreachable PARTITION OF public.handler_parent
      FOR VALUES FROM (0) TO (100);
  END done_unreachable;

  <<done_reachable>>
  BEGIN
    PERFORM 1 / 0;
    EXIT done_reachable;
  EXCEPTION WHEN raise_exception THEN
    CREATE TABLE public.p_handler_reachable PARTITION OF public.handler_parent
      FOR VALUES FROM (100) TO (200);
  END done_reachable;

  <<done_notice>>
  BEGIN
    RAISE NOTICE '%', 1 / 0;
    EXIT done_notice;
  EXCEPTION WHEN division_by_zero THEN
    CREATE TABLE public.p_handler_notice PARTITION OF public.handler_parent
      FOR VALUES FROM (200) TO (300);
  END done_notice;

  <<done_guard>>
  BEGIN
    EXIT done_guard WHEN 1 / 0 = 1;
    EXIT done_guard;
  EXCEPTION WHEN division_by_zero THEN
    CREATE TABLE public.p_handler_guard PARTITION OF public.handler_parent
      FOR VALUES FROM (300) TO (400);
  END done_guard;
END;
$$;
