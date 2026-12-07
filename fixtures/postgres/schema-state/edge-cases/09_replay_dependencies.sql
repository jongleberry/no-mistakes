CREATE TABLE replay_node (id integer);
ALTER TABLE replay_node ADD COLUMN parent_id integer REFERENCES replay_node, ADD PRIMARY KEY (id);
ALTER TABLE replay_node ADD COLUMN IF NOT EXISTS parent_id integer REFERENCES replay_node;

CREATE TABLE include_keys (id integer, code text, payload text, PRIMARY KEY (id) INCLUDE (payload), UNIQUE (code) INCLUDE (payload));

CREATE SEQUENCE released_pkey;
DROP SEQUENCE released_pkey;
CREATE TABLE released (id integer PRIMARY KEY);
ALTER SEQUENCE IF EXISTS missing OWNED BY NONE;

CREATE INDEX ON include_keys (lower(code));
DROP INDEX include_keys_lower_idx;
CREATE INDEX ON include_keys (lower(code), lower(payload)) INCLUDE (id);
DROP INDEX include_keys_lower_lower1_id_idx;

CREATE TABLE attach_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE attach_child (id integer);
ALTER TABLE attach_parent ATTACH PARTITION attach_child DEFAULT;
ALTER TABLE IF EXISTS missing DROP COLUMN id;

CREATE SCHEMA audit;
SET search_path TO $$audit$$;
CREATE TABLE dollar_path (id integer);
SET search_path TO audit, public;
CREATE TABLE audit.shadow_seq (id serial);
CREATE TABLE public.shadow_seq (id serial);

SET search_path TO pg_catalog;
DROP TABLE IF EXISTS shadow_seq;
