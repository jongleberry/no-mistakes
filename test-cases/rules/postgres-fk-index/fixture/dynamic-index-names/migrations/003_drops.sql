-- Created after the rename, so that no drop of a new name can mean it.
CREATE TABLE reads (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX votes_reads_idx ON reads (post_id);
-- A name that the rename may have given to the index of votes.
DROP INDEX old_votes_post_id_idx;
-- It does nothing when the index of likes has its new name.
DROP INDEX IF EXISTS likes_post_id_idx;
-- No rename can have touched this one.
DROP INDEX IF EXISTS pins_post_id_idx;
-- The rename gives the constraint of a unique index the new name too.
ALTER TABLE flags DROP CONSTRAINT old_flags_post_id_key;
