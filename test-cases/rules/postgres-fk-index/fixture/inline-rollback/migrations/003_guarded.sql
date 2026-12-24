-- Up Migration
DO $$ BEGIN
  IF current_setting('app.slim', true) = 'on' THEN
    DROP INDEX votes_post_id_idx;
  END IF;
END $$;

-- Down Migration
DO $$ BEGIN
  IF current_setting('app.slim', true) = 'on' THEN
    DROP INDEX pins_post_id_idx;
  END IF;
END $$;
