CREATE FUNCTION explain_only_sql() RETURNS int LANGUAGE sql AS $$
  EXPLAIN SELECT id FROM jobs FOR UPDATE;
  SELECT 1;
$$;

CREATE FUNCTION explain_false_sql() RETURNS int LANGUAGE sql AS $$
  EXPLAIN (ANALYZE false) SELECT id FROM jobs FOR UPDATE;
  SELECT 1;
$$;

CREATE FUNCTION explain_analyze_sql() RETURNS void LANGUAGE sql AS $$
  EXPLAIN ANALYZE SELECT id FROM jobs FOR UPDATE;
$$;

CREATE FUNCTION explain_analyze_opt_sql() RETURNS void LANGUAGE sql AS $$
  EXPLAIN (ANALYZE true) SELECT id FROM jobs FOR SHARE;
$$;
