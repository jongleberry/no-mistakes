DROP INDEX votes_post_id_idx;
-- No migration creates the indexes that these statements name first.
ALTER INDEX events_2024_old_idx RENAME TO events_2024_new_idx;
DO $$
BEGIN
  EXECUTE 'ALTER INDEX events_2025_old_idx RENAME TO events_2025_new_idx';
END $$;
DROP INDEX likes_post_id_idx;
DROP INDEX events_2024_new_idx;
-- The index of flags may be back: this one has its name now.
DROP INDEX flags_post_id_idx;
ALTER INDEX flags_built_by_hand_idx RENAME TO flags_post_id_idx;
