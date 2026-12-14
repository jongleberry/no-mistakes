CREATE TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TABLE app.items (id text, g text);
CREATE TABLE audit.items (id text, g text GENERATED ALWAYS AS (lower(id)) STORED);
ALTER TABLE items DROP COLUMN g;
ALTER TABLE items ADD COLUMN g text;
UPDATE items SET g = 'ordinary';
ALTER TABLE items ADD COLUMN derived text GENERATED ALWAYS AS (lower(id)) STORED;
UPDATE items SET derived = 'generated';
CREATE TABLE retired (id int);
CREATE TABLE app.retired (id int);
CREATE TABLE audit.retired (id int);
DROP TABLE retired;

CREATE TABLE single_match (id text, g text GENERATED ALWAYS AS (lower(id)) STORED);
SET search_path TO audit;
CREATE TABLE single_match (id text, g text GENERATED ALWAYS AS (lower(id)) STORED);
RESET search_path;
ALTER TABLE single_match DROP COLUMN g;
ALTER TABLE single_match ADD COLUMN IF NOT EXISTS g text;
UPDATE single_match SET g = 'ordinary';

CREATE TABLE public.ordered_peer (id int);
CREATE TABLE app.ordered_peer (id int);
CREATE SCHEMA IF NOT EXISTS audit;
SET search_path TO audit, public;
CREATE TABLE ordered_peer (id int);
RESET search_path;
ALTER TABLE ordered_peer ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
UPDATE public.ordered_peer SET g = 7;
