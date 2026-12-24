CREATE TABLE orders (
  id bigint PRIMARY KEY,
  code text NOT NULL,
  note text,
  slug text GENERATED ALWAYS AS (lower(code)) STORED,
  CONSTRAINT orders_slug_key UNIQUE (slug)
);
INSERT INTO orders (id, code, note) VALUES (1, 'First', 'seed')
ON CONFLICT ON CONSTRAINT orders_slug_key DO UPDATE SET note = EXCLUDED.note;
INSERT INTO orders (id, code) VALUES (2, 'Second')
ON CONFLICT ON CONSTRAINT orders_slug_key DO UPDATE SET code = EXCLUDED.code;
