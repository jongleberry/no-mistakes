CREATE TABLE entities (
  status text GENERATED ALWAYS AS (NULL) STORED
);

ALTER TABLE entities ADD CONSTRAINT ck CHECK ((status = 'on'::text));
