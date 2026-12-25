CREATE TABLE comments (
  id uuid PRIMARY KEY,
  author_id uuid NOT NULL,
  post_id uuid NOT NULL,
  parent_id uuid,
  FOREIGN KEY (author_id) REFERENCES users (id),
  CONSTRAINT comments_post_fk
    FOREIGN KEY (post_id) REFERENCES posts (id),
  FOREIGN KEY
    (parent_id) REFERENCES comments (id)
);

CREATE TABLE likes (id uuid PRIMARY KEY, user_id uuid, FOREIGN KEY (user_id) REFERENCES users (id));

CREATE TABLE IF NOT EXISTS reviews ( -- fk-index-allow: covers table-level keys only
  id uuid PRIMARY KEY,
  editor_id uuid REFERENCES users (id)
);

ALTER TABLE likes
  ADD COLUMN post_id uuid,
  ADD CONSTRAINT likes_post_fk
    FOREIGN KEY (post_id) REFERENCES posts (id);

DO $$
BEGIN
  CREATE TABLE audits (
    id uuid PRIMARY KEY,
    actor_id uuid,
    FOREIGN KEY (actor_id) REFERENCES users (id)
  );
END
$$;

DO $$
BEGIN
  EXECUTE '
    CREATE TABLE exports (
      id uuid PRIMARY KEY,
      owner_id uuid,
      FOREIGN KEY (owner_id) REFERENCES users (id)
    )';
END
$$;
