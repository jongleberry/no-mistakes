CREATE TABLE labels (
  "Kind" text
);

ALTER TABLE labels ADD CONSTRAINT ck CHECK (("Kind" IN ('a', 'b')));
