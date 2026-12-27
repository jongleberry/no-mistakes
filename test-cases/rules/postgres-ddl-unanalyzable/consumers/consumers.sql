-- no-mistakes-disable-next-line postgres-unparseable-sql: checked vendor dialect
INSERT INTO orders (id) VALUES (1) ON CONFLICT (id) DO UPDATE SET id = ;
INSERT INTO orders (id) VALUES (2) ON CONFLICT (id) DO UPDATE SET id = ;
