CREATE SCHEMA audit;
CREATE TABLE audit.versions (id integer PRIMARY KEY);

CREATE TYPE mood AS ENUM ('calm', 'busy');
CREATE FUNCTION rank_mood(value mood) RETURNS integer LANGUAGE sql AS $$ SELECT 1 + 1 $$;
CREATE FUNCTION other_rank() RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;

CREATE TABLE entries (id integer PRIMARY KEY, score integer NOT NULL, label text NOT NULL);
CREATE INDEX entries_score_idx ON entries (score);
CREATE UNIQUE INDEX entries_label_idx ON entries (label);
CREATE MATERIALIZED VIEW scoreboard AS SELECT id, score FROM entries WHERE score >= 10;
CREATE UNIQUE INDEX scoreboard_id_idx ON scoreboard (id);
