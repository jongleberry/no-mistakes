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
