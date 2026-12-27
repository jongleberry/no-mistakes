CREATE TABLE events (tenant bigint, title text, body text, archived boolean);
CREATE INDEX events_z ON events (tenant, title DESC) INCLUDE (body) WHERE NOT archived;
CREATE INDEX events_b ON events (tenant, title DESC) INCLUDE (body) WHERE NOT archived;
CREATE INDEX events_a ON events (tenant ASC, title DESC NULLS FIRST) INCLUDE (body) WHERE NOT archived;
CREATE INDEX events_other_include ON events (tenant, title DESC) INCLUDE (archived) WHERE NOT archived;
CREATE INDEX events_other_predicate ON events (tenant, title DESC) INCLUDE (body) WHERE archived;
CREATE INDEX events_other_order ON events (tenant, title ASC) INCLUDE (body) WHERE NOT archived;
CREATE INDEX events_other_nulls ON events (tenant, title DESC NULLS LAST) INCLUDE (body) WHERE NOT archived;
CREATE INDEX events_other_class ON events (tenant, title text_pattern_ops DESC) INCLUDE (body) WHERE NOT archived;
CREATE UNIQUE INDEX events_unique ON events (tenant, body);
CREATE UNIQUE INDEX events_also_unique ON events (tenant, body);
CREATE INDEX events_plain ON events (tenant, body);
CREATE INDEX events_extra_payload ON events (tenant, body) INCLUDE (archived);
CREATE INDEX events_removed ON events (tenant, body);
DROP INDEX events_removed;
CREATE INDEX events_allowed ON events (tenant, body); -- redundant-index-allow: retained for rollout
CREATE INDEX events_once ON events (body);
CREATE INDEX IF NOT EXISTS events_once ON events (body);
BEGIN;
CREATE INDEX events_rollback ON events (body);
ROLLBACK;
CREATE TABLE archived (id bigint PRIMARY KEY);
ALTER TABLE archived DROP CONSTRAINT archived_pkey;
CREATE INDEX archived_plain ON archived (id);
CREATE TABLE codes (key text);
CREATE INDEX codes_by_key_with_a_name_long_enough_to_be_cut_at_the_sixty_third_byte_one ON codes (key); CREATE INDEX IF NOT EXISTS codes_by_key_with_a_name_long_enough_to_be_cut_at_the_sixty_third_byte_two ON codes (key);

CREATE TABLE rolled_back (id bigint);
BEGIN;
ALTER TABLE rolled_back ADD UNIQUE (id);
ROLLBACK;
CREATE INDEX rolled_back_id ON rolled_back (id);

CREATE TABLE skipped (x bigint, y bigint);
CREATE INDEX skipped_a ON skipped (x); CREATE INDEX IF NOT EXISTS skipped_a ON skipped (y); CREATE INDEX skipped_z ON skipped (y);

CREATE TABLE reused (x bigint);
CREATE INDEX reused_a ON reused (x);
ALTER TABLE reused RENAME COLUMN x TO old_x;
ALTER TABLE reused ADD COLUMN x bigint;
CREATE INDEX reused_z ON reused (x);

CREATE TABLE old_parent (id bigint) PARTITION BY RANGE (id);
CREATE TABLE old_child (id bigint PRIMARY KEY);
ALTER TABLE old_parent ATTACH PARTITION old_child FOR VALUES FROM (1) TO (100);
DROP TABLE old_parent;
CREATE TABLE old_child (id bigint);
CREATE INDEX old_child_id ON old_child (id);

CREATE TABLE busy (id bigint);
CREATE TABLE occupied (x bigint);
CREATE INDEX IF NOT EXISTS busy ON occupied (x);
CREATE INDEX occupied_z ON occupied (x);

CREATE TABLE parent (id bigint) PARTITION BY RANGE (id);
CREATE TABLE child PARTITION OF parent FOR VALUES FROM (1) TO (100);
CREATE INDEX child_z ON child (id);
CREATE INDEX parent_id ON parent (id);
CREATE INDEX child_a ON child (id);
