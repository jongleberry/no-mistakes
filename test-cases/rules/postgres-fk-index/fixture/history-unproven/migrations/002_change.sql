DO $$ BEGIN
  IF current_setting('app.slim', true) = 'on' THEN
    DROP INDEX comments_post_id_idx;
  END IF;
END $$;
-- Only the index of votes.comment_id is in doubt.
DO $$ BEGIN
  IF EXISTS (SELECT 1 FROM pg_class WHERE relname = 'votes_comment_id_idx') THEN
    DROP INDEX votes_comment_id_idx;
  END IF;
END $$;
DO $$ BEGIN
  IF current_setting('app.slim', true) = 'on' THEN
    ALTER TABLE pins DROP CONSTRAINT pins_post_key;
  END IF;
END $$;
-- The second index of reads.post_id stays.
DO $$ BEGIN
  IF current_setting('app.slim', true) = 'on' THEN
    DROP INDEX reads_post_id_idx;
  END IF;
END $$;
-- A drop before the foreign key does not remove it.
DROP TABLE IF EXISTS invoices;
ALTER TABLE invoices ADD CONSTRAINT invoices_post_fkey FOREIGN KEY (post_id) REFERENCES posts (id);
-- A guarded constraint and a view of another migration set cannot drop an index.
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'holds_state_check') THEN
    ALTER TABLE holds ADD CONSTRAINT holds_state_check CHECK (state <> '');
  END IF;
END $$;
ALTER VIEW IF EXISTS post_overview RENAME COLUMN title TO headline;
