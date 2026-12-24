DO $$ BEGIN
  IF current_setting('app.strict', true) = 'on' THEN
    ALTER TABLE comments DROP CONSTRAINT comments_state_check;
    ALTER TABLE comments ADD CONSTRAINT comments_state_check CHECK (state <> '') NOT VALID;
  END IF;
END $$;
DO $$ BEGIN
  IF current_setting('app.strict', true) = 'on' THEN
    ALTER TABLE comments VALIDATE CONSTRAINT comments_body_check;
  END IF;
END $$;
-- Another migration set creates accounts; its second add has no validate after it.
ALTER TABLE accounts ADD CONSTRAINT accounts_name_check CHECK (name <> '') NOT VALID;
ALTER TABLE accounts VALIDATE CONSTRAINT accounts_name_check;
ALTER TABLE accounts DROP CONSTRAINT accounts_name_check;
ALTER TABLE accounts ADD CONSTRAINT accounts_name_check CHECK (name <> 'x') NOT VALID;
