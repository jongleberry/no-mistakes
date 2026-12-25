DO $$
DECLARE
  plan json;
BEGIN
  EXECUTE 'EXPLAIN (FORMAT JSON) SELECT id FROM events' INTO plan;
  RAISE NOTICE '%', plan;
END
$$;
