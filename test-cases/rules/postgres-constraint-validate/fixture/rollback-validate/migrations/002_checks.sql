-- migrate:up
-- Only the Down part validates this one, so a deployed database never does.
ALTER TABLE posts ADD CONSTRAINT posts_title_check CHECK (length(title) > 2) NOT VALID;
-- 003 validates this one and drops the next one with its table.
ALTER TABLE orders ADD CONSTRAINT orders_total_check CHECK (total > 0) NOT VALID;
ALTER TABLE drafts ADD CONSTRAINT drafts_title_check CHECK (title <> '') NOT VALID;
-- No file creates this table, so the names alone decide.
ALTER TABLE archived_posts ADD CONSTRAINT archived_posts_title_check CHECK (title <> '') NOT VALID;

-- migrate:down
ALTER TABLE posts VALIDATE CONSTRAINT posts_title_check;
ALTER TABLE orders VALIDATE CONSTRAINT orders_total_check;
ALTER TABLE drafts VALIDATE CONSTRAINT drafts_title_check;
ALTER TABLE archived_posts VALIDATE CONSTRAINT archived_posts_title_check;
-- An add that only runs here counts the validate beside it.
ALTER TABLE votes ADD CONSTRAINT votes_score_check CHECK (score > 0) NOT VALID;
ALTER TABLE votes VALIDATE CONSTRAINT votes_score_check;
