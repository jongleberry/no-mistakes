CREATE TABLE events (
  id uuid PRIMARY KEY,
  created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) VIRTUAL,
  stored_value integer GENERATED ALWAYS AS (1) STORED,
  default_value integer GENERATED ALWAYS AS (2),
  sequence_number bigint GENERATED ALWAYS AS IDENTITY
);
