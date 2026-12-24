ALTER TABLE comments DROP CONSTRAINT comments_state_check;
ALTER TABLE comments ADD CONSTRAINT comments_state_check CHECK (state IN ('open', 'closed')) NOT VALID;
