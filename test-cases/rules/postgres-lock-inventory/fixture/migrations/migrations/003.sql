CREATE FUNCTION keep_item() RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  EXECUTE format('SELECT id FROM %I FOR UPDATE', 'dynamic_items');
  -- lock-reason: prevents: concurrent edits; writer: item worker
  PERFORM id FROM t FOR SHARE;
END;
$$;

CREATE FUNCTION describe_item() RETURNS text LANGUAGE sql AS $$
  SELECT 'SELECT id FROM t FOR UPDATE';
$$;
