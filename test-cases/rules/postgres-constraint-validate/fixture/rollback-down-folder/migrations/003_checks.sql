-- Only the rollback of 002 removes this one.
ALTER TABLE comments ADD CONSTRAINT comments_state_check CHECK (state <> '') NOT VALID;
-- The rollback of 001 takes the key along; its neighbour stays and is validated.
ALTER TABLE votes ADD CONSTRAINT votes_post_fk FOREIGN KEY (post_id) REFERENCES posts (id) NOT VALID, ADD CONSTRAINT votes_score_check CHECK (score > 0) NOT VALID;
ALTER TABLE votes VALIDATE CONSTRAINT votes_score_check;
ALTER TABLE drafts ADD CONSTRAINT drafts_title_check CHECK (title <> '') NOT VALID;
