ALTER TABLE comments ADD CONSTRAINT comments_state_check CHECK (state IN ('open', 'closed')) NOT VALID;
ALTER TABLE comments ADD CONSTRAINT comments_title_check CHECK (length(title) > 2) NOT VALID;
ALTER TABLE comments VALIDATE CONSTRAINT comments_title_check;
