-- No migration creates the parents. An attached index goes when its parent is dropped.
ALTER INDEX visits_by_hand_idx ATTACH PARTITION visits_0_post_id_idx;
ALTER INDEX visits_kept_idx ATTACH PARTITION visits_1_post_id_idx;
DROP INDEX visits_by_hand_idx;
