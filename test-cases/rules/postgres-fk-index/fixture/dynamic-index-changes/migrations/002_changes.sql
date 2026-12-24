-- None of these takes an index away.
DO $$
DECLARE part record;
BEGIN
  FOR part IN SELECT 'visits_0_post_id_idx' AS name LOOP
    EXECUTE format('ALTER INDEX visits_post_id_idx ATTACH PARTITION %I', part.name);
    EXECUTE format('COMMENT ON INDEX %I IS %L', part.name, 'finds the visits of a post');
    EXECUTE format('ALTER INDEX %I SET (fillfactor = 70)', part.name);
  END LOOP;
END $$;
