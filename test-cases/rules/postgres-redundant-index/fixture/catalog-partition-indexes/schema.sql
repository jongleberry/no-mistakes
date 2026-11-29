CREATE TABLE owners (id integer PRIMARY KEY);

CREATE TABLE events (
    owner_id integer NOT NULL,
    code text NOT NULL,
    payload text NOT NULL
) PARTITION BY RANGE (owner_id);
CREATE TABLE events_hidden PARTITION OF events FOR VALUES FROM (0) TO (10);
CREATE TABLE events_visible PARTITION OF events FOR VALUES FROM (10) TO (20);
ALTER TABLE events_visible ADD FOREIGN KEY (owner_id) REFERENCES owners (id);

CREATE INDEX events_code_idx ON events (code);
CREATE INDEX events_hidden_owner_idx ON events_hidden (owner_id);
CREATE INDEX events_hidden_owner_code_idx ON events_hidden (owner_id, code);
CREATE INDEX events_visible_code_payload_idx ON events_visible (code, payload);
CREATE INDEX events_visible_owner_idx ON events_visible (owner_id);
CREATE INDEX events_visible_owner_code_idx ON events_visible (owner_id, code);
CREATE INDEX events_visible_gin_idx ON events_visible USING gin (to_tsvector('simple', payload))
    WHERE payload <> '';
