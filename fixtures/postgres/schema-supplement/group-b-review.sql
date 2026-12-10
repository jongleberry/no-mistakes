CREATE SCHEMA audit;
CREATE TABLE audit.versions (id integer PRIMARY KEY);

CREATE TYPE mood AS ENUM ('calm', 'busy');
CREATE FUNCTION rank_mood(value mood) RETURNS integer LANGUAGE sql AS $$ SELECT 1 + 1 $$;
CREATE FUNCTION other_rank() RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
CREATE FUNCTION default_score(value integer DEFAULT 1) RETURNS integer LANGUAGE sql AS $$ SELECT value * 10 $$;
CREATE FUNCTION session_label(value text) RETURNS text LANGUAGE sql SET search_path TO public AS $$ SELECT value || '!' $$;

CREATE TABLE entries (id integer PRIMARY KEY, score integer NOT NULL, label text NOT NULL, run_id integer NOT NULL);
CREATE INDEX entries_score_idx ON entries (score);
CREATE UNIQUE INDEX entries_label_idx ON entries (label);
CREATE INDEX entries_run_id_idx ON entries (run_id);
CREATE MATERIALIZED VIEW scoreboard AS SELECT id, score FROM entries WHERE score >= 10;
CREATE UNIQUE INDEX scoreboard_id_idx ON scoreboard (id);
CREATE MATERIALIZED VIEW activity_clock AS SELECT now() AS refreshed_at;
CREATE MATERIALIZED VIEW legacy_no_refresh AS SELECT 1 AS id;
CREATE MATERIALIZED VIEW obsolete_refresh AS SELECT id FROM entries;
CREATE UNIQUE INDEX obsolete_refresh_id_idx ON obsolete_refresh (id);
