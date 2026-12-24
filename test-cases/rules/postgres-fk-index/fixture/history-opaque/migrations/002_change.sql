-- One statement can drop both indexes. It is one diagnostic.
DO $$ BEGIN
  IF current_setting('app.slim', true) = 'on' THEN
    DROP INDEX comments_post_id_idx, comments_reader_id_idx;
  END IF;
END $$;
