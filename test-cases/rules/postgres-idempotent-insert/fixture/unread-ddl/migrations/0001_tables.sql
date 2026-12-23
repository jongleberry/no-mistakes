CREATE SCHEMA legacy;
CREATE EXTENSION hstore;
CREATE TYPE mood AS ENUM ('ok', 'sad');
CREATE DOMAIN email AS text;
CREATE SEQUENCE invoice_number;
CREATE FUNCTION slugify(value text) RETURNS text LANGUAGE sql IMMUTABLE RETURN lower(value);
CREATE TABLE products (
  id bigint PRIMARY KEY,
  title text NOT NULL,
  feeling mood
);
CREATE TABLE orders (
  id bigint PRIMARY KEY,
  note text
);
-- A generated arbiter: the upsert must still be judged from these facts.
CREATE TABLE labels (
  id bigint PRIMARY KEY,
  title text NOT NULL,
  color text,
  slug text GENERATED ALWAYS AS (lower(title)) STORED UNIQUE
);
CREATE TABLE legacy.events (
  id bigint PRIMARY KEY,
  note text
);
CREATE TABLE event_copies (PRIMARY KEY (id)) INHERITS (legacy.events);
