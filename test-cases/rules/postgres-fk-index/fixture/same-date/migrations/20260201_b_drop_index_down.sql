-- The rollback of the file before it.
CREATE INDEX votes_post_id_idx ON votes (post_id);
