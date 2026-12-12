CREATE SCHEMA catalog_studio;
SET search_path = catalog_studio, pg_catalog;

CREATE TYPE finish AS ENUM ('matte', 'gloss|satin', E'line\nfeed', E'line\\nfeed');

CREATE TABLE palettes (
  palette_id integer GENERATED ALWAYS AS IDENTITY PRIMARY KEY
) PARTITION BY RANGE (palette_id);

CREATE TABLE samples (sample_path text)
PARTITION BY LIST (split_part(sample_path, E'\\', 1));

CREATE TABLE "tiles|`" (
  tile_id integer PRIMARY KEY,
  palette_id integer REFERENCES palettes (palette_id),
  "finish|`" finish NOT NULL DEFAULT 'matte',
  label text COLLATE "C" DEFAULT E'\\|' UNIQUE,
  note text DEFAULT E'line\nfeed',
  CONSTRAINT positive_tile_id CHECK (tile_id > 0)
);
COMMENT ON TABLE "tiles|`" IS 'Tiles for the *sample* [display] <wall>.';
COMMENT ON COLUMN "tiles|`"."finish|`" IS E'Gloss | satin\n# finish note';
CREATE INDEX tiles_palette ON "tiles|`" (palette_id) INCLUDE ("finish|`");

CREATE MATERIALIZED VIEW tile_labels AS SELECT label FROM "tiles|`";

CREATE FUNCTION tile_note() RETURNS text LANGUAGE sql IMMUTABLE AS $body$
SELECT 'Kiln
```
note';
$body$;
