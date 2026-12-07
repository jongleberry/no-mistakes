CREATE TABLE copy_modifier_source (
  "Id" integer GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  score integer DEFAULT 7 CONSTRAINT copy_modifier_positive CHECK (score > 0),
  points integer GENERATED ALWAYS AS (score * 2) STORED
);
COMMENT ON COLUMN copy_modifier_source.score IS 'Original score';

CREATE TEMPORARY TABLE copy_modifier_temp (
  LIKE copy_modifier_source INCLUDING INDEXES EXCLUDING ALL INCLUDING IDENTITY,
  postscript integer[] DEFAULT ARRAY[1, 2]
);
CREATE TABLE copy_modifier_composed (
  local_before integer[] DEFAULT ARRAY[3, 4],
  LIKE public.copy_modifier_source
    INCLUDING COMPRESSION INCLUDING STATISTICS INCLUDING STORAGE
    INCLUDING CONSTRAINTS INCLUDING COMMENTS INCLUDING GENERATED
    EXCLUDING GENERATED INCLUDING DEFAULTS,
  local_after integer
);
COMMENT ON COLUMN copy_modifier_composed.score IS NULL;
