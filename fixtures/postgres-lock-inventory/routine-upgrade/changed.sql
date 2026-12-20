CREATE PROCEDURE reserve_item() LANGUAGE plpgsql AS $$
BEGIN
  -- lock-reason: prevents: concurrent edits; writer: item worker
  SELECT id FROM other_table FOR NO KEY UPDATE;
END;
$$;
