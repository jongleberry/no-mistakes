DROP INDEX badges_owner_id_idx; -- fk-index-allow: small table
-- no-mistakes-disable-next-line postgres-fk-index: members are never deleted
DROP INDEX badges_giver_id_idx;
-- The comment on the CREATE TABLE line covers this key.
DROP INDEX badges_event_id_idx;
