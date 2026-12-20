CREATE PROCEDURE reserve_item() LANGUAGE plpgsql AS $$
BEGIN
  -- lock-reason: prevents: concurrent edits; writer: item worker
  SELECT id FROM t FOR NO KEY UPDATE;
END;
$$;
CREATE PROCEDURE reserve_other() LANGUAGE plpgsql AS $$
BEGIN
  -- lock-reason: prevents: concurrent edits; writer: item worker
  SELECT id FROM t FOR NO KEY UPDATE;
END;
$$;
