-- migrate:up
CREATE TABLE comments (id uuid PRIMARY KEY, state text, body text, title text);
ALTER TABLE comments ADD CONSTRAINT comments_state_check CHECK (state IN ('open')) NOT VALID;
ALTER TABLE comments VALIDATE CONSTRAINT comments_state_check;
ALTER TABLE comments ADD CONSTRAINT comments_title_check CHECK (title <> '') NOT VALID;
ALTER TABLE comments VALIDATE CONSTRAINT comments_title_check;
ALTER TABLE comments ADD CONSTRAINT comments_body_check CHECK (body <> '') NOT VALID;

-- migrate:down
ALTER TABLE comments DROP CONSTRAINT comments_body_check;
ALTER TABLE comments DROP CONSTRAINT comments_title_check;
ALTER TABLE comments DROP CONSTRAINT comments_state_check;
DROP TABLE comments;
