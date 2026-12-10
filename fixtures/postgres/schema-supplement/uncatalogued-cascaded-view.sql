CREATE TABLE accounts (id bigint, legacy_id bigint);
CREATE VIEW legacy_ids AS SELECT a.legacy_id FROM accounts a JOIN accounts b ON b.id = a.id;
ALTER TABLE accounts DROP COLUMN legacy_id CASCADE;
