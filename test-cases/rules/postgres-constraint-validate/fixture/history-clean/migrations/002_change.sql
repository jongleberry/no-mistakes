ALTER TABLE comments DROP CONSTRAINT comments_state_check;
ALTER TABLE comments ADD CONSTRAINT comments_state_check CHECK (state IN ('open', 'closed')) NOT VALID;
ALTER TABLE comments VALIDATE CONSTRAINT comments_state_check;
ALTER TABLE comments DROP CONSTRAINT comments_id_check;
ALTER TABLE comments RENAME CONSTRAINT comments_body_check TO comments_body_present;
ALTER TABLE comments VALIDATE CONSTRAINT comments_body_present;
DROP TABLE drafts;
ALTER TABLE notes RENAME TO memos;
ALTER TABLE memos VALIDATE CONSTRAINT notes_body_check;
ALTER TABLE items VALIDATE CONSTRAINT items_name_check;
ALTER TABLE posts
  VALIDATE CONSTRAINT posts_slug_check;
ALTER TABLE posts
  DROP CONSTRAINT posts_title_check;
