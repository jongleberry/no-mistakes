CREATE TABLE users (
  id uuid PRIMARY KEY,
  login_count integer NOT NULL
);
COMMENT ON TABLE users IS 'People who can sign in.';
CREATE TABLE user_tags (
  user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  tag text NOT NULL,
  PRIMARY KEY (user_id, tag)
);
COMMENT ON TABLE user_tags IS 'One tag per row.';
CREATE TABLE posts (
  id uuid PRIMARY KEY,
  title text,
  author_user_id uuid REFERENCES users (id) ON DELETE CASCADE,
  updated_at timestamptz,
  created_at timestamptz,
  CONSTRAINT posts_title CHECK (title <> '')
);
COMMENT ON TABLE posts IS 'Articles written by people.';
CREATE INDEX idx_posts_b ON posts (created_at, id);
CREATE INDEX idx_posts_author ON posts (author_user_id);
ALTER TABLE posts ADD CONSTRAINT posts_ck CHECK (title <> 'x') NOT VALID;
ALTER TABLE posts VALIDATE CONSTRAINT posts_ck;
CREATE FUNCTION fa() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.updated_at = now(); IF NEW.title IS NULL THEN NEW.title = TG_ARGV[0]; END IF; RETURN NEW; END $$;
