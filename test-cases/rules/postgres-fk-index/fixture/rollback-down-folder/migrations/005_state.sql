-- A real later step: the index goes with its second column.
ALTER TABLE marks DROP COLUMN state;
-- The key goes with its renamed column.
ALTER TABLE shares RENAME COLUMN article_id TO post_id;
ALTER TABLE shares DROP COLUMN post_id;
