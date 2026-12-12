CREATE TYPE target_kind AS ENUM ('row');

CREATE TABLE comments (
  table_name target_kind
);
