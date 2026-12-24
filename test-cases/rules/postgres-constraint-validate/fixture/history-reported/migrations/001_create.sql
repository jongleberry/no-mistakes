CREATE TABLE comments (id uuid PRIMARY KEY, state text NOT NULL, body text NOT NULL);
ALTER TABLE comments ADD CONSTRAINT comments_state_check CHECK (state IN ('open')) NOT VALID;
ALTER TABLE comments VALIDATE CONSTRAINT comments_state_check;
ALTER TABLE comments ADD CONSTRAINT comments_body_check CHECK (body <> '') NOT VALID;
CREATE TABLE posts (id uuid PRIMARY KEY, slug text, title text);
ALTER TABLE posts
  ADD CONSTRAINT posts_slug_check
  CHECK (slug <> '')
  NOT VALID;
