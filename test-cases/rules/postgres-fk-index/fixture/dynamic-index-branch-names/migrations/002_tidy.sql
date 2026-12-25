-- The same with whole statements. Only the index of votes is in doubt.
DO $$
DECLARE
  found record;
  statement text;
BEGIN
  FOR found IN SELECT pages FROM index_sizes WHERE name = 'votes_post_id_idx' LOOP
    IF found.pages = 0 THEN
      statement := 'DROP INDEX votes_post_id_idx';
    ELSE
      statement := 'ALTER INDEX votes_post_id_idx RENAME TO votes_post_idx';
    END IF;
    EXECUTE statement;
  END LOOP;
END $$;
