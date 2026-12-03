CREATE TABLE stale_key (id integer PRIMARY KEY);
CREATE TABLE proven_key (id integer PRIMARY KEY);
ALTER TABLE stale_key DROP CONSTRAINT stale_key_pkey;
