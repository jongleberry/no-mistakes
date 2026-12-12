CREATE TABLE widgets (id integer);
CREATE VIEW widget_ids AS SELECT id FROM widgets;
ALTER VIEW widget_ids RENAME COLUMN id TO widget_id;
CREATE MATERIALIZED VIEW renamed_source AS SELECT widget_id FROM widget_ids;
CREATE UNIQUE INDEX renamed_source_id ON renamed_source (widget_id);

CREATE VIEW grouped_ids AS SELECT id FROM widgets GROUP BY id;
ALTER VIEW grouped_ids RENAME COLUMN id TO widget_id;
CREATE MATERIALIZED VIEW grouped_source AS SELECT widget_id FROM grouped_ids;
CREATE UNIQUE INDEX grouped_source_id ON grouped_source (widget_id);

CREATE TABLE samples (id integer);
CREATE VIEW grouped_counts AS SELECT id, count(*) AS total FROM samples GROUP BY id;
ALTER VIEW grouped_counts RENAME COLUMN total TO item_count;
CREATE MATERIALIZED VIEW counted_source AS SELECT id, item_count FROM grouped_counts;
CREATE UNIQUE INDEX counted_source_id ON counted_source (id);
