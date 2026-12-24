DO $$
DECLARE unused record;
BEGIN
  FOR unused IN SELECT indexrelname FROM pg_stat_user_indexes WHERE idx_scan = 0 LOOP
    EXECUTE format('DROP INDEX %I', unused.indexrelname);
  END LOOP;
END $$;
-- Created after the drops, so that none of them removed it.
CREATE TABLE likes (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX likes_post_id_idx ON likes (post_id);
