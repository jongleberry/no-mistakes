CREATE TYPE mood AS ENUM ('ok', 'sad');
CREATE TABLE orders (
  id bigint PRIMARY KEY,
  note text
);
CREATE TABLE labels (
  id bigint PRIMARY KEY,
  title text NOT NULL,
  color text,
  slug text GENERATED ALWAYS AS (lower(title)) STORED UNIQUE
);
CREATE TABLE events (
  id bigint PRIMARY KEY,
  note text
) PARTITION BY RANGE (id);
CREATE TABLE events_old (
  id bigint PRIMARY KEY,
  note text
);
-- The next migration may change the generated columns of these two.
CREATE TABLE prices (
  id bigint PRIMARY KEY,
  title text,
  note text
);
CREATE TABLE metrics (
  id bigint PRIMARY KEY,
  title text,
  note text
) PARTITION BY RANGE (id);
CREATE TABLE metrics_old (
  id bigint PRIMARY KEY,
  title text,
  note text
);
