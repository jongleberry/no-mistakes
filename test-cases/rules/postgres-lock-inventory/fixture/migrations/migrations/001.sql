DO $$
DECLARE
  child record;
BEGIN
  FOR child IN
    SELECT parts.relid::regclass AS old_name
    FROM unnest(ARRAY['idx_a'::regclass]) AS parent(index_id)
    CROSS JOIN LATERAL pg_partition_tree(parent.index_id) AS parts
  LOOP
    EXECUTE format('ALTER INDEX %s RENAME TO %I', child.old_name, 'x');
  END LOOP;
END $$;
-- lock-reason: prevents: wrong scope; writer: outer comment
CREATE FUNCTION guard_item() RETURNS trigger LANGUAGE plpgsql AS $guard$
BEGIN
  SELECT 1 FROM t WHERE id = NEW.t_id FOR UPDATE;
  RETURN NEW;
END;
$guard$;

CREATE PROCEDURE reserve_item() LANGUAGE plpgsql AS $$
BEGIN
  -- lock-reason: prevents: concurrent edits; writer: item worker
  SELECT id FROM t FOR NO KEY UPDATE;
END;
$$;

CREATE FUNCTION read_item() RETURNS int LANGUAGE sql AS $$
  -- lock-reason: prevents: concurrent deletion; writer: item cleanup
  SELECT id FROM t FOR KEY SHARE;
$$;
