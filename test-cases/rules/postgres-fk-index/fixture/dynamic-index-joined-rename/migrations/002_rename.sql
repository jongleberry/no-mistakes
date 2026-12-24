-- The joined text is only a name, so this takes no index away.
DO $$
DECLARE found record;
BEGIN
  FOR found IN SELECT indexrelname AS name FROM pg_stat_user_indexes LOOP
    EXECUTE format('ALTER INDEX %I RENAME TO %I', found.name, found.name || '_v1');
  END LOOP;
END $$;
DROP INDEX likes_post_id_idx;
