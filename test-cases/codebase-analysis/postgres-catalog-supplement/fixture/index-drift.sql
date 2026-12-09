CREATE TABLE disputed (id bigint NOT NULL);
CREATE INDEX "old.idx" ON disputed (id DESC);
CREATE TABLE inventory (id bigint NOT NULL);
CREATE INDEX inventory_present_idx ON inventory (id) WHERE id IS NOT NULL;
CREATE TABLE empty_observed (id bigint NOT NULL);
CREATE SCHEMA audit;
CREATE TABLE audit.unobserved (id bigint NOT NULL);
