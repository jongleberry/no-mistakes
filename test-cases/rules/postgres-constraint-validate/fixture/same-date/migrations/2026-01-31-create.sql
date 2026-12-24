CREATE TABLE comments (id uuid PRIMARY KEY, state text, title text);
ALTER TABLE comments ADD CONSTRAINT comments_state_check CHECK (state IN ('open')) NOT VALID;
ALTER TABLE comments VALIDATE CONSTRAINT comments_state_check;
ALTER TABLE comments ADD CONSTRAINT comments_title_check CHECK (title <> '') NOT VALID;
ALTER TABLE comments VALIDATE CONSTRAINT comments_title_check;
