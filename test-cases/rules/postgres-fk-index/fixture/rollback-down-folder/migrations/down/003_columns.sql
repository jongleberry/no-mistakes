ALTER TABLE votes DROP COLUMN post_id;
ALTER TABLE reads DROP COLUMN seen_at;
DROP INDEX pins_post_id_idx;
