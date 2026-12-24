-- The column gets a new name after its index is gone.
DROP INDEX comments_post_id_idx;
ALTER TABLE comments RENAME COLUMN post_id TO article_id;
-- A drop that may not run cannot bring the index back.
DROP INDEX votes_post_id_idx;
DO $$ BEGIN
  IF current_setting('app.slim', true) = 'on' THEN
    DROP INDEX votes_state_idx;
  END IF;
END $$;
-- This one may.
DROP INDEX reads_post_id_idx;
DO $$ BEGIN
  IF current_setting('app.slim', true) = 'on' THEN
    DROP INDEX reads_state_idx; CREATE INDEX reads_post_state_idx ON reads (post_id, state);
  END IF;
END $$;
-- An index under the new name.
DROP INDEX pins_post_id_idx;
ALTER TABLE pins RENAME COLUMN post_id TO article_id;
CREATE INDEX pins_article_id_idx ON pins (article_id);
