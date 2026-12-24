-- Drops the old index of each table, and gives the new one its final name.
DO $$
DECLARE swap record;
BEGIN
  FOR swap IN SELECT name, built, final FROM index_swaps LOOP
    EXECUTE format('DROP INDEX %I', swap.name || '_post_id_idx');
    EXECUTE format('ALTER INDEX %I RENAME TO %I', swap.built, swap.final);
  END LOOP;
END $$;
