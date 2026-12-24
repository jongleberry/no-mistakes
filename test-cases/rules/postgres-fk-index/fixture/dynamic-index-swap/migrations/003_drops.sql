DROP INDEX votes_post_id_old;
-- The swap gave this name to the new index of votes.
DROP INDEX votes_post_id_idx;
-- The index of likes has this name after both renames.
DROP INDEX likes_post_id_v2;
