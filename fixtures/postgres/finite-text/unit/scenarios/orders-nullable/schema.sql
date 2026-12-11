CREATE TABLE orders (
  kind text
);

ALTER TABLE orders ADD CONSTRAINT ck CHECK (((kind IS NULL) OR (kind = ANY (ARRAY['a'::text, 'b'::text]))));
