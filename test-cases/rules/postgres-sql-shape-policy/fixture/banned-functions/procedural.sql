DO $$ BEGIN
  IF CASE WHEN true THEN pg_sleep(1) ELSE NULL END IS NULL THEN NULL; END IF;
END $$;
CREATE FUNCTION wait_condition() RETURNS void LANGUAGE plpgsql AS $$ BEGIN
  IF pg_sleep(1) IS NULL THEN
    SELECT pg_sleep_for('1 second');
  ELSE PERFORM pg_sleep_until(now()); END IF;
  RETURN QUERY SELECT pg_sleep(1);
END $$;
CREATE PROCEDURE wait_cte() LANGUAGE plpgsql AS $$ BEGIN
  WITH timer AS (SELECT pg_sleep(1)) SELECT * FROM timer;
END $$;
DO $$ BEGIN RAISE NOTICE '%', pg_sleep(1) USING HINT = pg_sleep_for('1 second')::text; END $$;
DO $$ DECLARE result text; BEGIN result := pg_sleep_for('1 second')::text; END $$;
DO $$ BEGIN WHILE pg_sleep(1) IS NULL LOOP NULL; END LOOP; END $$;
DO $$ BEGIN ASSERT pg_sleep(1) IS NULL; END $$;
DO $$ DECLARE v interval DEFAULT pg_sleep_for('1 second'); BEGIN NULL; END $$;
DO $$ BEGIN CASE pg_sleep(1) WHEN pg_sleep_for('1 second')::text THEN NULL; END CASE; END $$;
DO $$ DECLARE item int; BEGIN FOREACH item IN ARRAY ARRAY[pg_sleep(1)] LOOP NULL; END LOOP; END $$;
DO $$ BEGIN FOR idx IN 1..CASE WHEN pg_sleep(1) IS NULL THEN 1 ELSE 2 END LOOP NULL; END LOOP; END $$;
