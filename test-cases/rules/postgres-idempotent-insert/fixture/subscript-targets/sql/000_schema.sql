CREATE TYPE slot AS (x integer, tags integer[]);
CREATE TABLE foo (id integer PRIMARY KEY, n integer, values integer[], grid integer[], p slot, ps slot[]);
