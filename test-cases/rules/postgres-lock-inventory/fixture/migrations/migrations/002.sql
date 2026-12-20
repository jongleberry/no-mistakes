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
