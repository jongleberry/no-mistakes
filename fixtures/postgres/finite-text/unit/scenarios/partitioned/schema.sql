CREATE TABLE parts (
  status TEXT
) PARTITION BY RANGE (status);

ALTER TABLE parts ADD CONSTRAINT ck CHECK ((status = 'open'::text));
