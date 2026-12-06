CREATE TABLE entries (nullable_key integer, stable_key integer, ordinary_key integer);
CREATE UNIQUE INDEX entries_nullable_key_idx ON entries (nullable_key) NULLS NOT DISTINCT;
CREATE UNIQUE INDEX entries_stable_key_idx ON entries (stable_key) NULLS NOT DISTINCT;
CREATE UNIQUE INDEX entries_ordinary_key_idx ON entries (ordinary_key) NULLS DISTINCT;
