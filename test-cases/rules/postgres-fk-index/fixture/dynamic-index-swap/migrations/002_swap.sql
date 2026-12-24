DO $$
BEGIN
  IF to_regclass('votes_post_id_old') IS NULL THEN
    ALTER INDEX comments_post_id_idx RENAME TO comments_post_id_old;
    ALTER INDEX comments_post_id_new RENAME TO comments_post_id_idx;
    ALTER INDEX votes_post_id_idx RENAME TO votes_post_id_old;
    ALTER INDEX votes_post_id_new RENAME TO votes_post_id_idx;
    ALTER INDEX likes_post_id_idx RENAME TO likes_post_id_v1;
    ALTER INDEX likes_post_id_v1 RENAME TO likes_post_id_v2;
  END IF;
END $$;
-- The new index of comments is still there.
DROP INDEX comments_post_id_old;
