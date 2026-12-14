CREATE TABLE public.range_part (id integer);

DO $$
BEGIN
  IF current_setting('app.prune', true) = 'yes' THEN
    BEGIN COMMIT; END;
    DROP TABLE public.range_part;
  END IF;
END;
$$;

CREATE TABLE public.loop_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.loop_default PARTITION OF public.loop_parent DEFAULT;

DO $$
DECLARE
  i integer := 0;
BEGIN
  LOOP
    i := i + 1;
    CREATE TABLE public.loop_kept PARTITION OF public.loop_parent
      FOR VALUES FROM (0) TO (100);
    COMMIT;
    CONTINUE;
  END LOOP;
  ROLLBACK;
END;
$$;
