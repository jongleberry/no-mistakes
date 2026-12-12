CREATE TABLE links (
  id uuid,
  target_type text,
  target_id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE posts (
  id uuid,
  article_type text,
  author_id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE widgets (
  id uuid
);

ALTER TABLE widgets ADD UNIQUE (id);
ALTER TABLE links ADD CONSTRAINT links_target_id_fkey FOREIGN KEY (target_id) REFERENCES widgets (id) ON DELETE CASCADE;
