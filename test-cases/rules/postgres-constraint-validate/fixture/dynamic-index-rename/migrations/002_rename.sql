-- Renames every index of a partition tree. It validates no constraint.
DO $$
DECLARE child record;
BEGIN
  FOR child IN
    SELECT parts.relid::regclass AS old_name, replace(c.relname, 'old', 'new') AS new_name
    FROM pg_partition_tree('events_old_idx'::regclass) AS parts
    JOIN pg_class AS c ON c.oid = parts.relid
  LOOP
    EXECUTE format('ALTER INDEX %s RENAME TO %I', child.old_name, child.new_name);
  END LOOP;
END $$;
