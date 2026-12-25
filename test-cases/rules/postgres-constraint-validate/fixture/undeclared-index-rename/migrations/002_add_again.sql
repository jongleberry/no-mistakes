ALTER TABLE votes DROP CONSTRAINT votes_weight_check;
ALTER TABLE votes ADD CONSTRAINT votes_weight_check CHECK (weight > 1) NOT VALID;
-- No migration creates this index. Its rename validates no constraint.
ALTER INDEX events_2024_old_idx RENAME TO events_2024_new_idx;
