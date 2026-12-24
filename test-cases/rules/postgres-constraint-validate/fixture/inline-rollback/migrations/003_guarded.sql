-- Up Migration
DO $$ BEGIN
  IF current_setting('app.strict', true) = 'on' THEN
    ALTER TABLE comments VALIDATE CONSTRAINT comments_body_check;
  END IF;
END $$;

-- Down Migration
DO $$ BEGIN
  IF current_setting('app.strict', true) = 'on' THEN
    ALTER TABLE comments DROP CONSTRAINT comments_title_check;
  END IF;
END $$;
