CREATE SCHEMA shared;
CREATE TABLE shared.external_parent (tags text[] PRIMARY KEY);
CREATE TABLE entries (
    tags text[] NOT NULL DEFAULT '{}',
    changed_tags text[] NOT NULL DEFAULT '{}',
    cast_text text DEFAULT '001',
    CONSTRAINT entries_match_fk FOREIGN KEY (tags) REFERENCES shared.external_parent (tags),
    CONSTRAINT entries_drift_fk FOREIGN KEY (changed_tags) REFERENCES shared.external_parent (tags)
);
CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;
