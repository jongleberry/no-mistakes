-- Renamed, validated under the new name, then dropped: nothing is left to report.
ALTER TABLE items RENAME TO things;
ALTER TABLE things VALIDATE CONSTRAINT items_name_check;
DROP TABLE things;
ALTER TABLE posts RENAME CONSTRAINT posts_title_check TO posts_title_present;
ALTER TABLE posts VALIDATE CONSTRAINT posts_title_present;
ALTER TABLE posts DROP CONSTRAINT posts_title_present;
-- Dropped, added again and renamed: the second constraint has no validate.
ALTER TABLE notes DROP CONSTRAINT notes_body_check;
ALTER TABLE notes ADD CONSTRAINT notes_body_check CHECK (length(body) > 2) NOT VALID;
ALTER TABLE notes RENAME TO memos;
ALTER TABLE votes DROP CONSTRAINT votes_score_check;
ALTER TABLE votes ADD CONSTRAINT votes_score_check CHECK (score > 1) NOT VALID;
ALTER TABLE votes RENAME CONSTRAINT votes_score_check TO votes_score_range;
-- No add goes with this one.
ALTER TABLE posts VALIDATE CONSTRAINT posts_slug_check;
