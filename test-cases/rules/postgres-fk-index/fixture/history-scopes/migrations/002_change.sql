-- Only one of the two tables of this name loses its index.
DROP INDEX archive.items_order_id_idx;
DROP INDEX CONCURRENTLY IF EXISTS labels_order_id_idx;
-- One of the two keys that a single statement added is gone; the other one never had an index.
ALTER TABLE refunds DROP CONSTRAINT refunds_order_fkey;
-- no-mistakes-disable-next-line postgres-fk-index
DROP INDEX notes_order_id_idx;
DROP INDEX holds_order_id_idx; -- fk-index-allow: orders are never deleted
DROP INDEX IF EXISTS unknown_idx;
