CREATE TABLE copy_template (
  id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  code integer DEFAULT 5 UNIQUE,
  score integer GENERATED ALWAYS AS (code + 1) STORED,
  CONSTRAINT positive_code CHECK (code > 0),
  CONSTRAINT local_score CHECK (score > 0) NO INHERIT
);
COMMENT ON COLUMN copy_template.score IS 'Derived value';
CREATE INDEX copy_template_score_idx ON copy_template (score DESC);
CREATE TABLE copy_from_template (
  extra_before text,
  LIKE copy_template INCLUDING ALL EXCLUDING DEFAULTS,
  extra_after boolean NOT NULL
);
CREATE TABLE copy_plain (LIKE copy_template);
CREATE TABLE copy_defaults (LIKE copy_template INCLUDING DEFAULTS);
CREATE TABLE copy_inherited (code integer DEFAULT 9, extra text) INHERITS (copy_template);

CREATE TABLE copy_partition_root (
  id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  value integer NOT NULL DEFAULT 4,
  CONSTRAINT positive_value CHECK (value > 0)
) PARTITION BY RANGE (id);
CREATE INDEX copy_partition_root_value_idx ON copy_partition_root (value DESC);
CREATE TABLE copy_partition_child PARTITION OF copy_partition_root (
  value WITH OPTIONS DEFAULT 8
) FOR VALUES FROM (0) TO (10);
