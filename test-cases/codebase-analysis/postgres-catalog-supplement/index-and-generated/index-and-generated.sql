CREATE TABLE events (
  id bigint NOT NULL,
  cents integer NOT NULL,
  dollars numeric GENERATED ALWAYS AS (cents / 100.0) STORED
);
CREATE INDEX events_id_idx ON events (id);
CREATE INDEX ON events ((cents + 1));

CREATE TABLE docs (
  id bigint NOT NULL,
  code text NOT NULL
);
CREATE INDEX docs_code_opclass_idx ON docs (code text_pattern_ops);
CREATE INDEX docs_code_collate_idx ON docs (code COLLATE "C");

CREATE TABLE metrics (
  id bigint NOT NULL
) PARTITION BY RANGE (id);
CREATE INDEX metrics_id_idx ON metrics (id);
CREATE TABLE metrics_p1 PARTITION OF metrics FOR VALUES FROM (1) TO (100);
