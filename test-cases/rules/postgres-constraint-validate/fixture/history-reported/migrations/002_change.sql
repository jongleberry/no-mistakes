-- The validation above was for the constraint that this drops.
ALTER TABLE comments DROP CONSTRAINT comments_state_check;
ALTER TABLE comments ADD CONSTRAINT comments_state_check CHECK (state IN ('open', 'closed')) NOT VALID;
ALTER TABLE comments RENAME CONSTRAINT comments_body_check TO comments_body_present;
