DO $$
DECLARE found record;
BEGIN
  FOR found IN SELECT 'post_id_idx' AS suffix LOOP
    EXECUTE format('ALTER INDEX votes_%s RENAME TO old_votes_%s', found.suffix, found.suffix);
    EXECUTE format('ALTER INDEX likes_%s RENAME TO old_likes_%s', found.suffix, found.suffix);
    EXECUTE format('ALTER INDEX flags_%s RENAME TO old_flags_%s', found.suffix, found.suffix);
  END LOOP;
END $$;
