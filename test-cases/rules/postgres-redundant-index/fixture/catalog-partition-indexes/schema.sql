CREATE TABLE owners (id integer PRIMARY KEY);

CREATE TABLE events (
    owner_id integer NOT NULL,
    code text NOT NULL,
    payload text NOT NULL
) PARTITION BY RANGE (owner_id);
CREATE TABLE events_hidden PARTITION OF events FOR VALUES FROM (0) TO (10);
CREATE TABLE events_visible PARTITION OF events FOR VALUES FROM (10) TO (20);
ALTER TABLE events_visible ADD FOREIGN KEY (owner_id) REFERENCES owners (id);

CREATE INDEX events_code_idx ON events (code) WHERE code IS NOT NULL;
CREATE INDEX events_hidden_owner_idx ON events_hidden (owner_id);
CREATE INDEX events_hidden_owner_code_idx ON events_hidden (owner_id, code);
CREATE INDEX events_visible_code_payload_idx ON events_visible (code, payload);
CREATE INDEX events_visible_owner_idx ON events_visible (owner_id);
CREATE INDEX events_visible_owner_code_idx ON events_visible (owner_id, code);
CREATE INDEX events_visible_gin_idx ON events_visible USING gin (to_tsvector('simple', payload))
    WHERE payload <> '';

CREATE SCHEMA external_partitions;
CREATE TABLE cross_schema_events (
    owner_id integer NOT NULL,
    code text NOT NULL
) PARTITION BY RANGE (owner_id);
CREATE TABLE external_partitions.cross_schema_branch PARTITION OF cross_schema_events
    FOR VALUES FROM (0) TO (20) PARTITION BY RANGE (owner_id);
CREATE TABLE external_partitions.cross_schema_leaf PARTITION OF external_partitions.cross_schema_branch
    FOR VALUES FROM (0) TO (10);
CREATE INDEX cross_schema_owner_idx ON external_partitions.cross_schema_leaf (owner_id);
CREATE INDEX cross_schema_owner_code_idx ON external_partitions.cross_schema_leaf (owner_id, code);

CREATE MATERIALIZED VIEW missing_index_inventory AS SELECT id FROM owners;
CREATE MATERIALIZED VIEW known_empty_index_inventory AS SELECT id FROM owners;

CREATE TABLE legacy_events (owner_id integer PRIMARY KEY, code text NOT NULL)
    PARTITION BY RANGE (owner_id);
CREATE TABLE legacy_events_visible PARTITION OF legacy_events FOR VALUES FROM (0) TO (10);
ALTER TABLE legacy_events_visible ADD FOREIGN KEY (owner_id) REFERENCES owners (id);
CREATE INDEX legacy_code_idx ON legacy_events_visible (code);
CREATE INDEX legacy_code_owner_idx ON legacy_events_visible (code, owner_id);
CREATE TABLE legacy_empty_events (owner_id integer) PARTITION BY RANGE (owner_id);

CREATE INDEX events_visible_payload_idx ON events_visible (payload);
CREATE INDEX events_visible_payload_owner_idx ON events_visible (payload, owner_id);
CREATE INDEX events_visible_expression_idx ON events_visible (lower(code));
CREATE INDEX events_visible_not_null_expression_idx ON events_visible (owner_id)
    WHERE length(code) IS NOT NULL;
