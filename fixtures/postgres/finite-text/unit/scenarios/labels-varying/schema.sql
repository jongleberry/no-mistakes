CREATE TABLE labels (
  kind character varying
);

ALTER TABLE labels ADD CONSTRAINT ck CHECK ((kind::character varying = 'open'::character varying));
