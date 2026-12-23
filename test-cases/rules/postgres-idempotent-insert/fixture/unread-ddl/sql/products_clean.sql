INSERT INTO products (id, title) VALUES ($1, $2) ON CONFLICT (id) DO UPDATE SET title = EXCLUDED.title;
INSERT INTO products (id, title) VALUES ($1, $2) ON CONFLICT ON CONSTRAINT products_pkey DO UPDATE SET title = EXCLUDED.title;
INSERT INTO products (id, subtitle) VALUES ($1, $2) ON CONFLICT (id) DO UPDATE SET subtitle = EXCLUDED.subtitle;
