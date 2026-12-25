CREATE TABLE comments (
  id uuid PRIMARY KEY,
  author_id uuid NOT NULL,
  post_id uuid NOT NULL,
  -- no-mistakes-disable-next-line postgres-fk-index: users are never deleted
  FOREIGN KEY (author_id) REFERENCES users (id), -- no-mistakes-disable-line postgres-require-fk-on-delete: same
  CONSTRAINT comments_post_fk -- fk-index-allow: posts are never deleted
    FOREIGN KEY (post_id) REFERENCES posts (id) ON DELETE RESTRICT
);

CREATE TABLE likes ( -- fk-index-allow: small table
  id uuid PRIMARY KEY,
  user_id uuid,
  FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

CREATE TABLE reviews (
  id uuid PRIMARY KEY,
  editor_id uuid REFERENCES users (id) ON DELETE CASCADE -- fk-index-allow: small table
);

ALTER TABLE likes -- fk-index-allow: small table
  ADD COLUMN post_id uuid,
  ADD CONSTRAINT likes_post_fk
    FOREIGN KEY (post_id) REFERENCES posts (id) ON DELETE CASCADE;

DO $$
BEGIN
  CREATE TABLE audits (
    id uuid PRIMARY KEY,
    actor_id uuid,
    FOREIGN KEY (actor_id) REFERENCES users (id) ON DELETE CASCADE -- fk-index-allow: small table
  );
END
$$;

DO $$
BEGIN
  EXECUTE '
    CREATE TABLE exports (
      id uuid PRIMARY KEY,
      owner_id uuid,
      FOREIGN KEY (owner_id) REFERENCES users (id) ON DELETE CASCADE -- fk-index-allow: small table
    )';
END
$$;
