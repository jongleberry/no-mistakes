CREATE TABLE comments (id uuid PRIMARY KEY, state text NOT NULL, body text NOT NULL);
CREATE TABLE drafts (id uuid PRIMARY KEY, body text);
CREATE TABLE notes (id uuid PRIMARY KEY, body text);
ALTER TABLE comments ADD CONSTRAINT comments_state_check CHECK (state IN ('open')) NOT VALID;
ALTER TABLE comments VALIDATE CONSTRAINT comments_state_check;
ALTER TABLE comments ADD CONSTRAINT comments_id_check CHECK (id IS NOT NULL) NOT VALID;
ALTER TABLE comments ADD CONSTRAINT comments_body_check CHECK (body <> '') NOT VALID;
ALTER TABLE drafts ADD CONSTRAINT drafts_body_check CHECK (body <> '') NOT VALID;
ALTER TABLE notes ADD CONSTRAINT notes_body_check CHECK (body <> '') NOT VALID;
ALTER TABLE public.items ADD CONSTRAINT items_name_check CHECK (name <> '') NOT VALID;
CREATE TABLE posts (id uuid PRIMARY KEY, slug text, title text);
ALTER TABLE posts
  ADD CONSTRAINT posts_slug_check
  CHECK (slug <> '')
  NOT VALID,
  ADD CONSTRAINT posts_title_check
  CHECK (title <> '')
  NOT VALID;
