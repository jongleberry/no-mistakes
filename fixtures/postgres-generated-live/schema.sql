CREATE TABLE readings (
  id integer PRIMARY KEY,
  magnitude integer GENERATED ALWAYS AS (abs(id)) STORED
);
CREATE TABLE samples (
  id integer PRIMARY KEY,
  magnitude integer GENERATED ALWAYS AS (abs(id)) STORED
);
